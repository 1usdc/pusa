//! Web 端账号密码登录页：未取得有效会话时覆盖整个应用。

#![cfg(all(target_arch = "wasm32", feature = "web"))]

use dioxus::prelude::*;

use crate::shell::style::{
    API_MODAL, API_MODAL_DESC, API_MODAL_FIELD, API_MODAL_INPUT, API_MODAL_SUBMIT, API_MODAL_TITLE,
    AUTH_LABEL,
};

#[component]
pub fn LoginPage(on_success: EventHandler<()>) -> Element {
    let mut username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let submit = EventHandler::new(move |_| {
        if busy() {
            return;
        }
        let user = username().trim().to_string();
        let pass = password();
        if user.is_empty() || pass.is_empty() {
            error.set(Some("请输入用户名和密码".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match crate::web::auth::login(&user, &pass).await {
                Ok(_) => on_success.call(()),
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    });

    rsx! {
        div {
            class: "fixed inset-0 z-[2000] flex items-center justify-center p-[2rem] bg-[var(--shadow-color)] backdrop-blur-[16px]",
            div { class: "{API_MODAL}",
                h1 { class: "{API_MODAL_TITLE}", "登录 Pusa" }
                p { class: "{API_MODAL_DESC}",
                    "使用管理员分配的用户名与密码登录。忘记密码可在服务器查看用户配置文件。"
                }
                if let Some(msg) = error() {
                    div {
                        class: "mt-[0.75rem] rounded-[0.8rem] border border-[var(--ac-color-fca5a5)] bg-[var(--ac-color-450a0a)] px-[1rem] py-[0.7rem] text-[0.85rem] font-[650] text-[var(--ac-color-fecaca)]",
                        role: "alert",
                        "{msg}"
                    }
                }
                div { class: "{API_MODAL_FIELD}",
                    label { class: "{AUTH_LABEL}", "用户名"
                        input {
                            r#type: "text",
                            class: "{API_MODAL_INPUT}",
                            autocomplete: "username",
                            placeholder: "用户名",
                            value: "{username()}",
                            oninput: move |e| username.set(e.value()),
                            onkeydown: move |e| {
                                if e.key() == Key::Enter {
                                    submit.call(());
                                }
                            },
                        }
                    }
                }
                div { class: "{API_MODAL_FIELD}",
                    label { class: "{AUTH_LABEL}", "密码"
                        input {
                            r#type: "password",
                            class: "{API_MODAL_INPUT}",
                            autocomplete: "current-password",
                            placeholder: "密码",
                            value: "{password()}",
                            oninput: move |e| password.set(e.value()),
                            onkeydown: move |e| {
                                if e.key() == Key::Enter {
                                    submit.call(());
                                }
                            },
                        }
                    }
                }
                div { class: "mt-[1.75rem]",
                    button {
                        class: "{API_MODAL_SUBMIT} w-full",
                        r#type: "button",
                        disabled: busy(),
                        onclick: move |_| submit.call(()),
                        if busy() { "登录中…" } else { "登录" }
                    }
                }
            }
        }
    }
}
