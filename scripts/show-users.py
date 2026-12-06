#!/usr/bin/env python3
"""把服务器上的 users.json 渲染成可读表格（从 stdin 读 JSON）。

用法：ssh host 'cat /path/data/users.json' | python3 scripts/show-users.py
"""
import json
import sys

ROLE_CN = {
    "admin": "管理员",
    "member": "成员",
    "user": "成员",
    "viewer": "只读",
}


def width(text: str) -> int:
    """按终端显示宽度算长度（CJK 占两格），保证表格对齐。"""
    return sum(2 if ord(ch) > 0x2E80 else 1 for ch in text)


def pad(text: str, target: int) -> str:
    return text + " " * max(0, target - width(text))


def main() -> int:
    raw = sys.stdin.read()
    if not raw.strip():
        print("（文件是空的）", file=sys.stderr)
        return 1
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as exc:
        print(f"解析 users.json 失败：{exc}", file=sys.stderr)
        return 1

    users = data.get("users") or []
    if not users:
        print("（没有任何用户）")
        return 0

    rows = []
    for u in users:
        username = str(u.get("username", ""))
        password = str(u.get("password", ""))
        role = ROLE_CN.get(str(u.get("role", "")), str(u.get("role", "")))
        state = "启用" if u.get("enabled", True) else "停用"
        rows.append((username, password, role, state))

    headers = ("用户名", "密码", "角色", "状态")
    widths = [max(width(headers[i]), max(width(r[i]) for r in rows)) + 2 for i in range(4)]

    print("".join(pad(headers[i], widths[i]) for i in range(4)).rstrip())
    print("-" * (sum(widths) - 1))
    for r in rows:
        print("".join(pad(r[i], widths[i]) for i in range(4)).rstrip())
    return 0


if __name__ == "__main__":
    sys.exit(main())