//! 桌面端 checkpoint：对标 Cursor 的快照 / 回撤。
//!
//! 每轮用户消息发送前把**工作区**做一次内容寻址快照（sha256 → 对象库，按 size+mtime
//! 增量复用上一份清单），回撤时把某个快照还原回工作区。
//!
//! 快照按「会话 + 用户消息轮次序号（ordinal，0 起）」定位，所以 fork 出的新会话只要
//! 前缀消息数一致，就能沿用父会话同一批快照（见 [`copy_bindings_before_ordinal`]）。
//!
//! 还原是破坏性的：清单里没有、且当前工作区里存在的文件会被删掉（Agent 这一轮新建的
//! 文件），所以调用方要先给当前状态补一份快照当备份。超过 [`MAX_FILE_BYTES`] 的文件
//! 与 [`IGNORED_DIRS`] 一律不参与快照，也不参与还原时的删除，避免误删大二进制/依赖。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use protocol::StoredChatMessageDto;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::files::app_data_dir;

/// 参与快照的单文件上限。
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// 每个工作区保留的快照条数，更旧的连同其独占对象一起回收。
const KEEP_PER_WORKSPACE: usize = 30;
/// 目录递归上限，防御异常嵌套。
const MAX_DEPTH: usize = 48;

/// 整目录跳过：构建产物、依赖、VCS 元数据与本应用自己的目录。
const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".pusa",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".cargo",
    ".gradle",
    ".dart_tool",
    ".venv",
    "venv",
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "coverage",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".parcel-cache",
    ".pnpm-store",
];

/// 按文件名跳过的垃圾文件。
const IGNORED_FILES: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini"];

/// 磁盘上一个可快照文件的现状。
#[derive(Clone, Copy, Debug)]
struct DiskEntry {
    size: u64,
    mtime_ns: i64,
    exec: bool,
}

/// 快照里的一条文件记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// 相对工作区根的路径，统一用 `/` 分隔。
    pub rel: String,
    /// 内容 sha256（hex）。
    pub hash: String,
    pub size: u64,
    /// 快照时的 mtime（纳秒），用于增量比对与还原跳过。
    pub mtime_ns: i64,
    /// Unix 可执行位。
    #[serde(default)]
    pub exec: bool,
}

/// 一轮快照的完整内容（单独落盘 `cp/<id>.json`）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub workspace: String,
    pub created_at: i64,
    /// 快照之前那条用户消息的摘要。
    pub label: String,
    pub files: Vec<FileEntry>,
}

/// 索引里保存的快照摘要。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointMeta {
    pub id: String,
    pub workspace: String,
    pub created_at: i64,
    pub label: String,
    pub file_count: usize,
    pub bytes: u64,
    /// 因体积/读取失败被跳过、因而回撤也碰不到的文件数。
    pub skipped: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    metas: Vec<CheckpointMeta>,
    /// conversation_id -> (用户消息轮次 ordinal -> checkpoint_id)
    #[serde(default)]
    bindings: BTreeMap<String, BTreeMap<usize, String>>,
}

/// 一次还原的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub workspace: String,
    pub written: usize,
    pub deleted: usize,
    pub skipped: usize,
}

/// fork 会话的历史覆盖层：DB 里没有前缀消息，靠它把回撤点之前的消息带进新窗口。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ForkSeed {
    pub parent_conversation_id: String,
    /// 回撤点（父会话里被点那条用户消息的 ordinal）。
    pub ordinal: usize,
    /// 分叉会话在侧栏 / 标题栏显示的名字。
    pub title: String,
    pub messages: Vec<StoredChatMessageDto>,
}

// —— 进程级并发防护 ————————————————————————————————

/// 正在跑的 Agent 轮次数。工作区根是进程级 env，多个窗口共用，快照/还原须与轮次互斥。
static RUNNING_TURNS: AtomicUsize = AtomicUsize::new(0);
/// 快照 id 序号。
static ID_SEQ: AtomicU32 = AtomicU32::new(0);

fn store_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub fn note_turn_started() {
    RUNNING_TURNS.fetch_add(1, Ordering::SeqCst);
}

pub fn note_turn_finished() {
    RUNNING_TURNS
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
            Some(v.saturating_sub(1))
        })
        .ok();
}

/// 是否有任意窗口正在跑 Agent 轮次（此时禁止回撤还原）。
pub fn any_turn_running() -> bool {
    RUNNING_TURNS.load(Ordering::SeqCst) > 0
}

// —— 路径与小工具 ——————————————————————————————————

fn store_root() -> PathBuf {
    let dir = std::env::var_os("PUSA_CHECKPOINT_STORE")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_data_dir().join("checkpoints"));
    let _ = fs::create_dir_all(dir.join("objects"));
    let _ = fs::create_dir_all(dir.join("cp"));
    dir
}

fn index_path() -> PathBuf {
    store_root().join("index.json")
}

fn manifest_path(id: &str) -> PathBuf {
    store_root().join("cp").join(format!("{id}.json"))
}

fn object_path(hash: &str) -> PathBuf {
    store_root()
        .join("objects")
        .join(&hash[..2.min(hash.len())])
        .join(hash)
}

fn forks_path() -> PathBuf {
    store_root().join("forks.json")
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn mtime_ns_of(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .map(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

fn is_exec(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

fn set_exec(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o111);
            let _ = fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn hash_bytes(buf: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(buf);
    let out = h.finalize();
    let mut s = String::with_capacity(64);
    for b in out {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// 工作区根归一化。
fn normalize_root(root: &Path) -> String {
    root.canonicalize()
        .unwrap_or_else(|_| root.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// 快照 / 还原的作用域守卫。
///
/// 还原会删掉「清单里没有」的文件，所以根目录一旦配歪（退化成家目录或盘根）代价极大，
/// 这里直接拒绝；同时要求目录真实存在。
fn guard_workspace(root: &Path) -> Result<(), String> {
    if !root.is_dir() {
        return Err(format!("工作区目录不存在：{}", root.display()));
    }
    if root.parent().is_none() || root.file_name().is_none() {
        return Err("工作区不能是文件系统根目录。".to_string());
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|h| !h.as_os_str().is_empty());
    if let Some(home) = home {
        if root == &home {
            return Err("工作区不能是用户主目录。".to_string());
        }
    }
    Ok(())
}

fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(value)?)?;
    fs::rename(&tmp, path)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

/// 收集工作区内所有「可快照」文件 → rel -> 现状。软链与非普通文件一律跳过。
fn walk(root: &Path) -> BTreeMap<String, DiskEntry> {
    let mut out = BTreeMap::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            if meta.is_dir() {
                if !IGNORED_DIRS.contains(&name.as_str()) {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
                continue;
            }
            if IGNORED_FILES.contains(&name.as_str()) {
                continue;
            }
            let Ok(rel_os) = path.strip_prefix(root) else {
                continue;
            };
            let rel = rel_os.to_string_lossy().replace('\\', "/");
            if rel.is_empty() {
                continue;
            }
            out.insert(
                rel,
                DiskEntry {
                    size: meta.len(),
                    mtime_ns: mtime_ns_of(&meta),
                    exec: is_exec(&meta),
                },
            );
        }
    }
    out
}

// —— 快照 ——————————————————————————————————————————

/// 上一份快照的文件表（同工作区最近一次），用于跳过未变动文件的重新哈希。
fn previous_files(workspace: &str) -> BTreeMap<String, FileEntry> {
    let index: Index = read_json(&index_path()).unwrap_or_default();
    index
        .metas
        .iter()
        .filter(|m| m.workspace == workspace)
        .max_by_key(|m| m.created_at)
        .and_then(|m| read_json::<Manifest>(&manifest_path(&m.id)))
        .map(|m| {
            m.files
                .into_iter()
                .map(|f| (f.rel.clone(), f))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default()
}

/// 为 `workspace` 打一份快照，并把该工作区剪枝到最近 [`KEEP_PER_WORKSPACE`] 份。
pub fn capture(workspace: &Path, label: &str) -> Result<Manifest, String> {
    let ws = normalize_root(workspace);
    guard_workspace(Path::new(&ws))?;
    let _guard = store_lock().lock();
    let prev = previous_files(&ws);
    let current = walk(Path::new(&ws));

    let root = Path::new(&ws);
    let mut files = Vec::with_capacity(current.len());
    let mut bytes = 0_u64;
    let mut skipped = 0_usize;
    for (rel, disk) in current {
        // size + mtime 与上一份一致且对象仍在 → 直接复用哈希（同 git 的 index 刷新）。
        let reused = prev
            .get(&rel)
            .filter(|f| f.size == disk.size && f.mtime_ns == disk.mtime_ns)
            .filter(|f| object_path(&f.hash).is_file())
            .map(|f| f.hash.clone());
        let hash = match reused {
            Some(hash) => hash,
            None => match fs::read(root.join(&rel)) {
                Ok(buf) => {
                    let hash = hash_bytes(&buf);
                    let dest = object_path(&hash);
                    if !dest.is_file() {
                        if let Some(parent) = dest.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        let tmp = dest.with_extension("part");
                        if fs::write(&tmp, &buf).is_err() {
                            skipped += 1;
                            continue;
                        }
                        let _ = fs::rename(&tmp, &dest);
                        if !dest.is_file() {
                            skipped += 1;
                            continue;
                        }
                    }
                    hash
                }
                // 读不到（占用 / 权限）：本轮不收录，回撤时也绝不删它。
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            },
        };
        bytes += disk.size;
        files.push(FileEntry {
            rel,
            hash,
            size: disk.size,
            mtime_ns: disk.mtime_ns,
            exec: disk.exec,
        });
    }

    let id = format!("cp-{}-{}", now_ms(), ID_SEQ.fetch_add(1, Ordering::Relaxed));
    let manifest = Manifest {
        id: id.clone(),
        workspace: ws.clone(),
        created_at: now_ms(),
        label: label.chars().take(120).collect(),
        files,
    };
    write_json(&manifest_path(&id), &manifest).map_err(|e| format!("写入快照清单失败：{e}"))?;

    let mut index: Index = read_json(&index_path()).unwrap_or_default();
    index.metas.push(CheckpointMeta {
        id: id.clone(),
        workspace: ws,
        created_at: manifest.created_at,
        label: manifest.label.clone(),
        file_count: manifest.files.len(),
        bytes,
        skipped,
    });
    prune(&mut index);
    write_json(&index_path(), &index).map_err(|e| format!("写入快照索引失败：{e}"))?;
    Ok(manifest)
}

/// 剪枝：每个工作区只留最近若干份，并回收不再被任何快照引用的对象。
fn prune(index: &mut Index) {
    prune_to(index, KEEP_PER_WORKSPACE);
}

/// [`prune`] 的可指定份数版本。
///
/// 对象是跨快照共享的（未变动的文件复用同一 blob），所以必须先算出留存快照的
/// 全部哈希，再删被剪快照的哈希，否则会误删仍在用的内容。
fn prune_to(index: &mut Index, keep: usize) {
    let mut by_ws: BTreeMap<String, Vec<CheckpointMeta>> = BTreeMap::new();
    for meta in index.metas.drain(..) {
        by_ws.entry(meta.workspace.clone()).or_default().push(meta);
    }
    let mut kept: Vec<CheckpointMeta> = Vec::new();
    let mut dead: Vec<CheckpointMeta> = Vec::new();
    for (_, mut metas) in by_ws {
        metas.sort_by_key(|m| m.created_at);
        let drop_count = metas.len().saturating_sub(keep);
        dead.extend(metas.drain(..drop_count));
        kept.append(&mut metas);
    }
    index.metas = kept;

    let live: BTreeMap<String, ()> = index
        .metas
        .iter()
        .filter_map(|m| read_json::<Manifest>(&manifest_path(&m.id)))
        .flat_map(|m| m.files.into_iter().map(|f| (f.hash, ())))
        .collect();
    for meta in &dead {
        if let Some(manifest) = read_json::<Manifest>(&manifest_path(&meta.id)) {
            for entry in manifest.files {
                if !live.contains_key(&entry.hash) {
                    let _ = fs::remove_file(object_path(&entry.hash));
                }
            }
        }
        let _ = fs::remove_file(manifest_path(&meta.id));
        for bindings in index.bindings.values_mut() {
            bindings.retain(|_, v| v != &meta.id);
        }
    }
    index.bindings.retain(|_, v| !v.is_empty());
}

/// 绑定「该会话第 `ordinal` 轮用户消息之前」的工作区快照。
pub fn bind(conversation_id: &str, ordinal: usize, checkpoint_id: &str) {
    let _guard = store_lock().lock();
    let mut index: Index = read_json(&index_path()).unwrap_or_default();
    index
        .bindings
        .entry(conversation_id.to_string())
        .or_default()
        .insert(ordinal, checkpoint_id.to_string());
    let _ = write_json(&index_path(), &index);
}

/// 取「该会话第 `ordinal` 轮用户消息之前」的快照清单。
pub fn checkpoint_for_message(conversation_id: &str, ordinal: usize) -> Option<Manifest> {
    let _guard = store_lock().lock();
    let id = read_json::<Index>(&index_path())?
        .bindings
        .get(conversation_id)?
        .get(&ordinal)
        .cloned()?;
    read_json::<Manifest>(&manifest_path(&id))
}

/// 把父会话前 `ordinal` 轮（0..ordinal）的快照绑定搬到 fork 会话，让新窗口继续可回撤。
pub fn copy_bindings_before_ordinal(parent: &str, fork: &str, ordinal: usize) -> usize {
    let _guard = store_lock().lock();
    let mut index: Index = read_json(&index_path()).unwrap_or_default();
    let Some(source) = index.bindings.get(parent).cloned() else {
        return 0;
    };
    let target = index.bindings.entry(fork.to_string()).or_default();
    let mut copied = 0;
    for (key, value) in source {
        if key < ordinal {
            target.insert(key, value);
            copied += 1;
        }
    }
    let _ = write_json(&index_path(), &index);
    copied
}

/// 还原到指定快照：覆盖变动的文件，删除快照之后新增的文件。
pub fn restore(manifest: &Manifest) -> Result<RestoreReport, String> {
    if any_turn_running() {
        return Err("仍有任务在运行，请先停止再回撤。".to_string());
    }
    let _guard = store_lock().lock();
    let root = Path::new(&manifest.workspace);
    guard_workspace(root)?;
    let mut report = RestoreReport {
        workspace: manifest.workspace.clone(),
        ..Default::default()
    };
    let wanted: BTreeMap<&str, &FileEntry> =
        manifest.files.iter().map(|f| (f.rel.as_str(), f)).collect();

    for rel in walk(root).keys() {
        if wanted.contains_key(rel.as_str()) {
            continue;
        }
        match fs::remove_file(root.join(rel)) {
            Ok(()) => report.deleted += 1,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => report.skipped += 1,
        }
    }

    for entry in &manifest.files {
        let dest = root.join(&entry.rel);
        if let Ok(meta) = fs::metadata(&dest) {
            // 体积与 mtime 都和快照一致 → 未变动，跳过。
            if meta.len() == entry.size && mtime_ns_of(&meta) == entry.mtime_ns {
                continue;
            }
        }
        let Ok(buf) = fs::read(object_path(&entry.hash)) else {
            report.skipped += 1;
            continue;
        };
        if let Some(parent) = dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&dest, &buf).is_err() {
            report.skipped += 1;
            continue;
        }
        if entry.exec {
            set_exec(&dest);
        }
        report.written += 1;
    }
    Ok(report)
}

// —— fork 会话历史覆盖层 ————————————————————————————

/// 保存一份 fork 历史（键为 fork 会话 id）。
pub fn save_fork(fork_conversation_id: &str, seed: ForkSeed) {
    let _guard = store_lock().lock();
    let mut forks: BTreeMap<String, ForkSeed> = read_json(&forks_path()).unwrap_or_default();
    forks.insert(fork_conversation_id.to_string(), seed);
    let _ = write_json(&forks_path(), &forks);
}

/// 读取 fork 历史；非 fork 会话返回 `None`。
pub fn load_fork(conversation_id: &str) -> Option<ForkSeed> {
    let _guard = store_lock().lock();
    read_json::<BTreeMap<String, ForkSeed>>(&forks_path())?
        .get(conversation_id)
        .cloned()
}

/// 把 fork 占位会话 id 上的历史与快照绑定迁到真正的会话 id。
pub fn adopt_fork(from: &str, to: &str) -> Option<ForkSeed> {
    let _guard = store_lock().lock();
    let mut forks: BTreeMap<String, ForkSeed> = read_json(&forks_path()).unwrap_or_default();
    let seed = forks.remove(from)?;
    forks.insert(to.to_string(), seed.clone());
    let _ = write_json(&forks_path(), &forks);

    let mut index: Index = read_json(&index_path()).unwrap_or_default();
    if let Some(bindings) = index.bindings.remove(from) {
        index
            .bindings
            .entry(to.to_string())
            .or_default()
            .extend(bindings);
        let _ = write_json(&index_path(), &index);
    }
    Some(seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 把对象库/索引指到临时目录，避免测试碰见用户真实的快照存储。
    fn ensure_test_store() {
        static ONCE: OnceLock<()> = OnceLock::new();
        ONCE.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("pusa-cp-store-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            std::env::set_var("PUSA_CHECKPOINT_STORE", dir);
        });
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pusa-cp-ws-{}-{}-{tag}",
            std::process::id(),
            ID_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        dir
    }

    #[test]
    fn restore_undoes_edits_and_deletes_new_files() {
        ensure_test_store();
        let ws = temp_dir("roundtrip");
        fs::write(ws.join("a.txt"), b"before").unwrap();
        fs::write(ws.join("sub/b.txt"), b"keep").unwrap();

        let manifest = capture(&ws, "第一轮").expect("capture");
        fs::write(ws.join("a.txt"), b"after").unwrap();
        fs::write(ws.join("new.txt"), b"agent created").unwrap();
        fs::remove_file(ws.join("sub/b.txt")).unwrap();

        let report = restore(&manifest).expect("restore");
        assert_eq!(report.written, 2, "a.txt 复原 + b.txt 找回");
        assert_eq!(report.deleted, 1, "new.txt 被删");
        assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "before");
        assert_eq!(fs::read_to_string(ws.join("sub/b.txt")).unwrap(), "keep");
        assert!(!ws.join("new.txt").exists());
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn ignored_dirs_are_never_captured_or_deleted() {
        ensure_test_store();
        let ws = temp_dir("ignored");
        fs::create_dir_all(ws.join("node_modules/pkg")).unwrap();
        fs::write(ws.join("node_modules/pkg/index.js"), b"dep").unwrap();
        fs::write(ws.join("src.rs"), b"fn main() {}").unwrap();

        let manifest = capture(&ws, "忽略目录").expect("capture");
        assert_eq!(manifest.files.len(), 1, "只收录 src.rs");
        fs::write(ws.join("node_modules/pkg/index.js"), b"changed").unwrap();
        let report = restore(&manifest).expect("restore");
        assert_eq!(report.deleted, 0, "依赖目录不参与删除");
        assert_eq!(
            fs::read_to_string(ws.join("node_modules/pkg/index.js")).unwrap(),
            "changed"
        );
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn prune_keeps_shared_objects_alive() {
        ensure_test_store();
        let ws = temp_dir("prune");
        fs::write(ws.join("a.txt"), b"shared blob content").unwrap();
        let first = capture(&ws, "first").expect("capture first");
        // 只加一个小文件：a.txt 与上一份共享同一 blob。
        fs::write(ws.join("b.txt"), b"only in second").unwrap();
        let second = capture(&ws, "second").expect("capture second");
        let shared = first.files.iter().find(|f| f.rel == "a.txt").unwrap();
        assert!(object_path(&shared.hash).is_file());

        let meta = |m: &Manifest| CheckpointMeta {
            id: m.id.clone(),
            workspace: m.workspace.clone(),
            created_at: m.created_at,
            label: m.label.clone(),
            file_count: m.files.len(),
            bytes: 1,
            skipped: 0,
        };
        let mut bindings: BTreeMap<String, BTreeMap<usize, String>> = BTreeMap::new();
        bindings.insert(
            "conv-prune".to_string(),
            [(0_usize, first.id.clone())].into_iter().collect(),
        );
        let mut index = Index {
            metas: vec![meta(&first), meta(&second)],
            bindings,
        };
        prune_to(&mut index, 1);

        assert!(
            object_path(&shared.hash).is_file(),
            "共享 blob 不能被误删：{}",
            shared.hash
        );
        assert_eq!(index.metas.len(), 1);
        assert_eq!(index.metas[0].id, second.id, "留下的是最近一份");
        assert!(
            index
                .bindings
                .values()
                .all(|b| b.values().all(|v| v != &first.id)),
            "指向已删快照的绑定要清掉"
        );
        let _ = fs::remove_dir_all(&ws);
    }
}
