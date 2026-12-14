//! Web 端后台管理页：仅管理员可见，负责增删用户与重置密码。

#![cfg(all(target_arch = "wasm32", feature = "web"))]

use dioxus::prelude::*;
use protocol::{UserDto, UserRole};

use crate::shell::style::{API_MODAL_INPUT, API_MODAL_SUBMIT, AUTH_LABEL};
use crate::web::auth;

fn tool_label(tool: &str) -> &'static str {
    match tool {
        "Read" => "读取文件（浏览）",
        "Write" => "写入文件",
        "Edit" => "编辑文件",
        "Grep" => "搜索文件内容",
        "Glob" => "搜索/列出文件",
        "semantic_search" => "语义搜索代码",
        "exec_bash" => "执行 shell 命令",
        "search_skills" => "检索已装备技能",
        "search_market_skills" => "检索技能市场",
        "install_skill" => "安装技能",
        "read_terminal_error" => "读取终端错误",
        "spawn_subagent" => "派生子 Agent",
        "Terminal" => "集成终端（服务器 shell 权限）",
        _ => "未知工具",
    }
}

#[component]
fn UserRow(
    user: UserDto,
    on_reset: EventHandler<String>,
    on_delete: EventHandler<String>,
    on_toggle: EventHandler<(String, bool)>,
    on_tools: EventHandler<String>,
) -> Element {
    let reset_name = user.username.clone();
    let delete_name = user.username.clone();
    let toggle_name = user.username.clone();
    let tools_name = user.username.clone();
    let is_admin = user.role.is_admin();
    let next_enabled = !user.enabled;
    rsx! {
        div {
            class: "flex items-center justify-between gap-[1rem] rounded-[0.9rem] border border-primary-2 bg-primary-1 px-[1rem] py-[0.75rem]",
            div { class: "flex min-w-0 flex-col gap-[0.15rem]",
                span { class: "truncate text-[0.92rem] font-bold text-secondary-1", "{user.username}" }
                span { class: "text-[0.75rem] font-semibold text-secondary-3",
                    "{user.role.as_str()} · " {if user.enabled { "启用" } else { "禁用" }}
                }
            }
            div { class: "flex shrink-0 items-center gap-[0.5rem]",
                button {
                    class: "h-[2.2rem] rounded-[0.7rem] border-0 px-[0.8rem] text-[0.78rem] font-bold text-secondary-1 bg-[var(--ac-color-eff6ff)]",
                    disabled: is_admin,
                    onclick: move |_| on_tools.call(tools_name.clone()),
                    if is_admin { "全部权限" } else { "权限" }
                }
                button {
                    class: "h-[2.2rem] rounded-[0.7rem] border-0 px-[0.8rem] text-[0.78rem] font-bold text-secondary-1 bg-[var(--ac-color-eff6ff)]",
                    onclick: move |_| on_toggle.call((toggle_name.clone(), next_enabled)),
                    if user.enabled { "禁用" } else { "启用" }
                }
                button {
                    class: "h-[2.2rem] rounded-[0.7rem] border-0 px-[0.8rem] text-[0.78rem] font-bold text-secondary-1 bg-[var(--ac-color-eff6ff)]",
                    onclick: move |_| on_reset.call(reset_name.clone()),
                    "重置密码"
                }
                button {
                    class: "h-[2.2rem] rounded-[0.7rem] border-0 px-[0.8rem] text-[0.78rem] font-bold text-[var(--ac-color-fecaca)] bg-[var(--ac-color-450a0a)]",
                    onclick: move |_| on_delete.call(delete_name.clone()),
                    "删除"
                }
            }
        }
    }
}

#[component]
pub fn AdminPage(on_close: EventHandler<()>) -> Element {
    let mut users = use_signal(Vec::<UserDto>::new);
    let mut all_tools = use_signal(Vec::<String>::new);
    let mut editing_user = use_signal(|| None::<String>);
    let mut editing_tools = use_signal(Vec::<String>::new);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut new_username = use_signal(String::new);
    let mut new_role = use_signal(|| UserRole::User);
    let mut refresh = use_signal(|| 0u32);
    let mut busy = use_signal(|| false);

    use_effect(move || {
        let _ = refresh();
        spawn(async move {
            match auth::fetch_users().await {
                Ok(list) => {
                    users.set(list.users);
                    error.set(None);
                }
                Err(msg) => error.set(Some(msg)),
            }
        });
    });

    use_effect(move || {
        spawn(async move {
            if let Ok(catalog) = auth::fetch_available_tools().await {
                all_tools.set(catalog.tools);
            }
        });
    });

    let on_reset = EventHandler::new(move |username: String| {
        spawn(async move {
            match auth::reset_password(&username).await {
                Ok(password) => notice.set(Some(format!(
                    "{username} 的新密码：{password}（请立即保存，此密码不会再次显示）"
                ))),
                Err(msg) => error.set(Some(msg)),
            }
        });
    });

    let on_delete = EventHandler::new(move |username: String| {
        spawn(async move {
            match auth::delete_user(&username).await {
                Ok(()) => {
                    notice.set(Some(format!("已删除用户 {username}")));
                    refresh += 1;
                }
                Err(msg) => error.set(Some(msg)),
            }
        });
    });

    let on_toggle = EventHandler::new(move |(username, enabled): (String, bool)| {
        spawn(async move {
            match auth::set_enabled(&username, enabled).await {
                Ok(()) => refresh += 1,
                Err(msg) => error.set(Some(msg)),
            }
        });
    });

    let on_tools = EventHandler::new(move |username: String| {
        if let Some(found) = users().into_iter().find(|u| u.username == username) {
            editing_tools.set(found.allowed_tools);
            editing_user.set(Some(username));
            error.set(None);
            notice.set(None);
        }
    });

    let save_tools = move |_| {
        let Some(username) = editing_user() else {
            return;
        };
        let selected = editing_tools();
        busy.set(true);
        spawn(async move {
            match auth::set_user_tools(&username, selected).await {
                Ok(_) => {
                    notice.set(Some(format!("已更新 {username} 的工具权限")));
                    editing_user.set(None);
                    refresh += 1;
                }
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    let create = move |_| {
        if busy() {
            return;
        }
        let name = new_username().trim().to_string();
        if name.is_empty() {
            error.set(Some("请输入用户名".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        notice.set(None);
        spawn(async move {
            match auth::create_user(&name, new_role(), None).await {
                Ok(result) => {
                    notice.set(Some(format!(
                        "已创建 {}；初始密码：{}（请立即保存）",
                        result.user.username, result.generated_password
                    )));
                    new_username.set(String::new());
                    refresh += 1;
                }
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div {
            class: "fixed inset-0 z-[1300] overflow-auto bg-[var(--shadow-color)] p-[2rem] backdrop-blur-[10px]",
            div {
                class: "mx-auto w-[min(860px,96vw)] box-border rounded-[1.4rem] border border-primary-2 bg-primary p-[2rem] shadow-[0_30px_90px_var(--shadow-color)]",
                div { class: "flex items-center justify-between gap-[1rem]",
                    h2 { class: "m-0 text-[1.35rem] font-black text-secondary-1", "用户管理" }
                    button {
                        class: "h-[2.4rem] rounded-[0.8rem] border-0 px-[1rem] text-[0.85rem] font-bold text-secondary-1 bg-[var(--ac-color-eff6ff)]",
                        onclick: move |_| on_close.call(()),
                        "关闭"
                    }
                }
                p { class: "mt-[0.5rem] text-[0.85rem] font-semibold text-secondary-3",
                    "新增用户时自动生成随机密码；忘记密码可在服务器查看用户配置文件。"
                }

                if let Some(msg) = notice() {
                    div {
                        class: "mt-[1rem] rounded-[0.8rem] border border-[var(--ac-color-86efac)] bg-[var(--ac-color-052e16)] px-[1rem] py-[0.7rem] text-[0.85rem] font-semibold break-all text-[var(--ac-color-bbf7d0)]",
                        "{msg}"
                    }
                }
                if let Some(msg) = error() {
                    div {
                        class: "mt-[1rem] rounded-[0.8rem] border border-[var(--ac-color-fca5a5)] bg-[var(--ac-color-450a0a)] px-[1rem] py-[0.7rem] text-[0.85rem] font-semibold text-[var(--ac-color-fecaca)]",
                        role: "alert",
                        "{msg}"
                    }
                }

                div { class: "mt-[1.5rem] flex flex-wrap items-end gap-[1rem]",
                    div { class: "min-w-[12rem] flex-1",
                        label { class: "{AUTH_LABEL}", "新用户名"
                            input {
                                r#type: "text",
                                class: "{API_MODAL_INPUT}",
                                placeholder: "小写字母、数字、- 和 _",
                                value: "{new_username()}",
                                oninput: move |e| new_username.set(e.value()),
                            }
                        }
                    }
                    div { class: "min-w-[8rem]",
                        label { class: "{AUTH_LABEL}", "角色"
                            select {
                                class: "{API_MODAL_INPUT}",
                                value: if new_role() == UserRole::Admin { "admin" } else { "user" },
                                onchange: move |e| {
                                    new_role.set(if e.value() == "admin" { UserRole::Admin } else { UserRole::User });
                                },
                                option { value: "user", "普通用户" }
                                option { value: "admin", "管理员" }
                            }
                        }
                    }
                    button {
                        class: "{API_MODAL_SUBMIT} min-w-[7rem]",
                        disabled: busy(),
                        onclick: create,
                        if busy() { "创建中…" } else { "添加用户" }
                    }
                }

                div { class: "mt-[1.75rem] flex flex-col gap-[0.6rem]",
                    for user in users() {
                        UserRow {
                            user,
                            on_reset,
                            on_delete,
                            on_toggle,
                            on_tools,
                        }
                    }
                }

                if let Some(username) = editing_user() {
                    div {
                        class: "fixed inset-0 z-[1400] overflow-auto bg-[var(--shadow-color)] p-[2rem] backdrop-blur-[10px]",
                        div {
                            class: "mx-auto w-[min(680px,96vw)] box-border rounded-[1.4rem] border border-primary-2 bg-primary p-[1.5rem] shadow-[0_30px_90px_var(--shadow-color)]",
                            div { class: "flex items-center justify-between gap-[1rem]",
                                h2 { class: "m-0 text-[1.15rem] font-black text-secondary-1", "工具权限 · {username}" }
                                button {
                                    class: "h-[2.2rem] rounded-[0.7rem] border-0 px-[0.9rem] text-[0.8rem] font-bold text-secondary-1 bg-[var(--ac-color-eff6ff)]",
                                    onclick: move |_| editing_user.set(None),
                                    "关闭"
                                }
                            }
                            p { class: "mt-[0.6rem] text-[0.8rem] font-semibold text-secondary-3",
                                "未勾选的工具会被服务端禁用；管理员始终拥有全部权限。"
                            }
                            div { class: "mt-[1rem] grid grid-cols-1 gap-[0.5rem] sm:grid-cols-2",
                                for tool in all_tools() {
                                    label {
                                        class: "flex items-center gap-[0.5rem] rounded-[0.7rem] border border-primary-2 bg-primary-1 px-[0.8rem] py-[0.6rem] text-[0.82rem] font-semibold text-secondary-1",
                                        input {
                                            r#type: "checkbox",
                                            checked: editing_tools().contains(&tool),
                                            onchange: move |e| {
                                                let t = tool.clone();
                                                if e.checked() {
                                                    editing_tools.with_mut(|list| {
                                                        if !list.contains(&t) { list.push(t); }
                                                    });
                                                } else {
                                                    editing_tools.with_mut(|list| {
                                                        if let Some(i) = list.iter().position(|x| x == &t) { list.remove(i); }
                                                    });
                                                }
                                            },
                                        }
                                        span { "{tool_label(&tool)}" }
                                    }
                                }
                            }
                            div { class: "mt-[1.2rem] flex justify-end",
                                button {
                                    class: "{API_MODAL_SUBMIT} min-w-[7rem]",
                                    disabled: busy(),
                                    onclick: save_tools,
                                    if busy() { "保存中…" } else { "保存权限" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
