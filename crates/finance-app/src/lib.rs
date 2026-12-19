pub mod bridge;
pub mod components;
pub mod platform;
pub mod state;
pub mod theme;
pub mod views;

use std::sync::OnceLock;

use dioxus::prelude::*;
use finance_core::{MovementMethod, format_cents_input};
use finance_store::SqliteRepository;

use components::icon::Icon;
use components::more_sheet::MoreSheet;
use state::{AppState, EntryCurrency, View};
use views::{
    account_transfer::Transfer, accounts::Accounts, add::Add, add_income::AddIncome,
    card_topup::CardTopUp, cards::Cards, categories::Categories, home::Home, income::Incomes,
    income_entry::IncomeEntry, payments::Payments, reports::Reports, search::Search,
    settings::Settings, shopping_list::ShoppingList,
};

static APP_STATE: OnceLock<AppState> = OnceLock::new();

pub fn run() {
    platform::init_logging();
    let path = platform::database_path().expect("ruta de base de datos");
    log::info!("base de datos: {path:?}");
    let repo = SqliteRepository::open(&path).expect("abrir base de datos");
    platform::cleanup_update_files();
    let mut state = AppState::new(repo);
    state::auto_backup(&state.repo.lock().expect("bloquear base de datos"), false);
    let backup_repo = state.repo.clone();
    state::start_auto_backup_loop(backup_repo);
    let rate_repo = state.repo.clone();
    state::start_rate_refresh_loop(rate_repo);
    #[cfg(feature = "self-update")]
    {
        let update_repo = state.repo.clone();
        state::start_update_check_loop(update_repo.clone());
        state::check_update_on_start(update_repo);
    }
    state.update_rate_from_api();
    let _ = APP_STATE.set(state);
    dioxus::launch(App);
}

#[derive(Props, Clone, PartialEq)]
struct TabProps {
    target: View,
    label: &'static str,
    icon: &'static str,
    active: bool,
    app_state: Signal<AppState>,
}

#[component]
fn Tab(props: TabProps) -> Element {
    let mut app_state = props.app_state;
    let target = props.target;
    let class = if props.active { "tab active" } else { "tab" };
    rsx! {
        button {
            class: class,
            onclick: move |_| app_state.write().set_view(target),
            Icon { name: props.icon, class: "tab-icon" }
            span { "{props.label}" }
        }
    }
}

#[component]
fn App() -> Element {
    let mut app_state = use_signal(|| APP_STATE.get().expect("estado inicializado").clone());
    bridge::use_bridge(app_state);
    let snapshot = app_state.read();
    let view = snapshot.view;
    let more_open = snapshot.more_open;
    let toast = snapshot.toast.clone();
    let locked = snapshot.locked;
    let pin_input = snapshot.pin_input.clone();
    let pin_error = snapshot.pin_error.clone();
    let biometric_unlock = snapshot.biometric_enabled;
    let evidence = snapshot.evidence_viewer.clone();
    let pending_delete_message = snapshot.pending_delete_message();
    let abono_info = snapshot.pending_abono_info();
    let abono_amount = snapshot.abono_amount.clone();
    let abono_currency = snapshot.abono_currency;
    let abono_feedback = snapshot.feedback.clone();
    let pending_payment_info = snapshot.pending_payment_info();
    let payment_pay_amount = snapshot.payment_pay_amount.clone();
    let payment_feedback = snapshot.feedback.clone();
    let pending_income_id = snapshot.pending_receive_income;
    let pending_income_modal = pending_income_id.and_then(|id| snapshot.pending_income_info(id));
    let receive_amount = snapshot.receive_amount.clone();
    let receive_feedback = snapshot.feedback.clone();
    let receive_method = snapshot.receive_method;
    let receive_category = snapshot.receive_category;
    let receive_account = snapshot.receive_account;
    let receive_date = snapshot.receive_date.clone();
    let receive_note = snapshot.receive_note.clone();
    let receive_uses_account = receive_method.uses_account();
    let receive_categories = snapshot
        .income_categories
        .iter()
        .map(|category| {
            (
                category.id,
                category.name.clone(),
                components::icon::icon_for_category(&category.name, category.icon.as_deref()),
            )
        })
        .collect::<Vec<_>>();
    let receive_accounts = snapshot
        .accounts
        .iter()
        .map(|account| {
            (
                account.id.get().to_string(),
                format!(
                    "{} · {}",
                    account.name,
                    if account.currency.as_str() == "USD" {
                        "USD"
                    } else {
                        "Bs"
                    }
                ),
            )
        })
        .collect::<Vec<_>>();
    let pending_restore = snapshot.pending_restore.clone();
    let restore_phase = snapshot.restore_phase;
    let show_whats_new = snapshot.show_whats_new;
    #[cfg(feature = "self-update")]
    let update_available = snapshot.update_available.clone();
    let theme = snapshot.current_theme().clone();
    let shell_class = format!("shell {}", theme.css_class);
    let root_font_size = match snapshot.text_scale.as_str() {
        "small" => 14,
        "large" => 18,
        _ => 16,
    };
    let installed_css = crate::theme::css_for_installed(&snapshot.themes);
    let styles = format!("{STYLES}\n{installed_css}\nhtml {{ font-size: {root_font_size}px; }}");
    drop(snapshot);

    use_effect(move || {
        let theme_id = app_state.read().current_theme().id.clone();
        bridge::request_theme(&theme_id);
    });

    use_effect(move || {
        if app_state.read().toast.is_some() {
            bridge::request_toast_clear();
        }
    });

    use_effect(move || {
        if app_state.read().restore_phase == crate::state::RestorePhase::Running {
            spawn(async move {
                let mut eval =
                    dioxus::document::eval("new Promise(r => setTimeout(r, 80)).then(() => true)");
                let _ = eval.recv::<bool>().await;
                if app_state.read().restore_phase == crate::state::RestorePhase::Running {
                    app_state.write().finish_restore();
                }
            });
        }
    });

    #[cfg(feature = "self-update")]
    let update_banner = rsx! {
        if let Some(version) = update_available {
            if view != View::Settings {
                button {
                    class: "update-banner",
                    onclick: move |_| app_state.write().set_view(View::Settings),
                    "Nueva versión disponible: v{version}. Toca para actualizar."
                }
            }
        }
    };
    #[cfg(not(feature = "self-update"))]
    let update_banner = rsx! {};

    let content = match view {
        View::Home => rsx! {
            Home { state: app_state, go_add: move |_| app_state.write().set_view(View::Add) }
        },
        View::Add => rsx! { Add { state: app_state } },
        View::Income => rsx! { Incomes { state: app_state } },
        View::AddIncome => rsx! { AddIncome { state: app_state } },
        View::Reports => rsx! { Reports { state: app_state } },
        View::Categories => rsx! { Categories { state: app_state } },
        View::Payments => rsx! { Payments { state: app_state } },
        View::Search => rsx! { Search { state: app_state } },
        View::Settings => rsx! { Settings { state: app_state } },
        View::Accounts => rsx! { Accounts { state: app_state } },
        View::Cards => rsx! { Cards { state: app_state } },
        View::Transfer => rsx! { Transfer { state: app_state } },
        View::CardTopUp => rsx! { CardTopUp { state: app_state } },
        View::ShoppingList => rsx! { ShoppingList { state: app_state } },
        View::IncomeEntry => rsx! { IncomeEntry { state: app_state } },
    };

    rsx! {
        style { "{styles}" }
        div { class: shell_class,
            header { class: "topbar",
                button {
                    class: "brand",
                    aria_label: "Ir a Inicio",
                    onclick: move |_| app_state.write().set_view(View::Home),
                    svg { class: "brand-mark", view_box: "0 0 256 256",
                        path { d: BRAND_SYMBOL_PATH, fill: "currentColor" }
                    }
                    div { class: "brand-copy",
                        h1 { "finanzasVZ" }
                        small { class: "muted brand-version", "v{platform::local_version().1}" }
                    }
                }
                button {
                    class: "settings-button",
                    aria_label: "Abrir configuración",
                    onclick: move |_| app_state.write().set_view(View::Settings),
                    Icon { name: "settings", class: "settings-icon" }
                }
            }
            main { class: "content", {content} }
            {update_banner}
            if let Some(message) = toast {
                div { class: "toast", role: "status", "{message}" }
            }
            if let Some(message) = pending_delete_message {
                div { class: "overlay", role: "dialog", aria_label: "Confirmar eliminación",
                    div { class: "modal confirm-modal",
                        h3 { "Eliminar registro" }
                        p { class: "muted", "{message}" }
                        div { class: "row-buttons",
                            button {
                                class: "chip grow",
                                onclick: move |_| app_state.write().cancel_remove(),
                                "Cancelar"
                            }
                            button {
                                class: "chip danger grow",
                                onclick: move |_| app_state.write().confirm_remove(),
                                "Eliminar"
                            }
                        }
                    }
                }
            }
            if let Some((name, remaining)) = abono_info {
                div { class: "overlay", role: "dialog", aria_label: "Abonar cuota",
                    div { class: "modal",
                        h3 { "Abonar a {name}" }
                        p { class: "muted", "Saldo pendiente: {crate::state::money_usd(remaining)}" }
                        label { class: "field-label", "Monto del abono" }
                        input {
                            class: "amount-input",
                            value: format_cents_input(&abono_amount, abono_currency.code()),
                            inputmode: "numeric",
                            placeholder: "0.00",
                            oninput: move |event| {
                                let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                app_state.write().abono_amount = digits;
                            },
                        }
                        div { class: "category-grid two",
                            button {
                                class: if abono_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                onclick: move |_| app_state.write().abono_currency = EntryCurrency::Usd,
                                "USD"
                            }
                            button {
                                class: if abono_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                onclick: move |_| app_state.write().abono_currency = EntryCurrency::Ves,
                                "Bs"
                            }
                        }
                        if let Some(message) = abono_feedback {
                            p { class: "feedback", "{message}" }
                        }
                        div { class: "row-buttons",
                            button {
                                class: "chip grow",
                                onclick: move |_| app_state.write().cancel_abono(),
                                "Cancelar"
                            }
                            button {
                                class: "primary grow",
                                onclick: move |_| app_state.write().confirm_abono(),
                                "Abonar"
                            }
                        }
                    }
                }
            }
            if let Some((name, remaining, currency_code)) = pending_payment_info {
                div { class: "overlay", role: "dialog", aria_label: "Pagar",
                    div { class: "modal",
                        h3 { "Pagar {name}" }
                        p { class: "muted", "Saldo pendiente: {crate::state::money_in(remaining, &currency_code)}" }
                        label { class: "field-label", "Monto a pagar" }
                        input {
                            class: "amount-input",
                            value: format_cents_input(&payment_pay_amount, &currency_code),
                            inputmode: "numeric",
                            placeholder: "0.00",
                            oninput: move |event| {
                                let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                app_state.write().payment_pay_amount = digits;
                            },
                        }
                        if let Some(message) = payment_feedback {
                            p { class: "feedback", "{message}" }
                        }
                        div { class: "row-buttons",
                            button {
                                class: "chip grow",
                                onclick: move |_| app_state.write().cancel_payment(),
                                "Cancelar"
                            }
                            button {
                                class: "primary grow",
                                onclick: move |_| app_state.write().confirm_payment(),
                                "Pagar"
                            }
                        }
                    }
                }
            }
            if let Some((name, amount_cents, currency_code)) = pending_income_modal {
                div { class: "overlay", role: "dialog", aria_label: "Recibir ingreso",
                    div { class: "modal",
                        h3 { "Recibir: {name}" }
                        p { class: "muted", "Monto pendiente: {crate::state::money_in(amount_cents, &currency_code)}" }

                        div { class: "modal-body",
                            label { class: "field-label", "Monto recibido" }
                            input {
                                class: "amount-input",
                                value: format_cents_input(&receive_amount, &currency_code),
                                inputmode: "numeric",
                                placeholder: "0.00",
                                oninput: move |event| {
                                    let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                    app_state.write().receive_amount = digits;
                                },
                            }

                            label { class: "field-label", "Método" }
                            div { class: "category-grid two",
                                for method in [MovementMethod::Cash, MovementMethod::BankTransfer, MovementMethod::Other] {
                                    button {
                                        class: if receive_method == method { "chip active" } else { "chip" },
                                        onclick: move |_| { app_state.write().receive_method = method; },
                                        Icon { name: method.icon(), class: "chip-icon" }
                                        span { "{method.label()}" }
                                    }
                                }
                            }

                            label { class: "field-label", "Categoría" }
                            div { class: "category-grid",
                                for (category_id, category_name, category_icon) in receive_categories {
                                    button {
                                        class: if receive_category == Some(category_id) { "chip active" } else { "chip" },
                                        onclick: move |_| { app_state.write().receive_category = Some(category_id); },
                                        Icon { name: category_icon, class: "chip-icon" }
                                        span { "{category_name}" }
                                    }
                                }
                            }

                            if receive_uses_account {
                                label { class: "field-label", "Cuenta de destino" }
                                select {
                                    class: "text-input",
                                    value: receive_account.map(|id| id.get().to_string()).unwrap_or_default(),
                                    onchange: move |event| {
                                        let parsed = event.value().parse::<i64>().ok().map(finance_core::AccountId::new);
                                        app_state.write().receive_account = parsed;
                                    },
                                    option { value: "", "Sin cuenta" }
                                    for (account_id, account_label) in receive_accounts {
                                        option { value: account_id, "{account_label}" }
                                    }
                                }
                            }

                            label { class: "field-label", "Fecha" }
                            input {
                                class: "text-input",
                                r#type: "date",
                                value: receive_date,
                                oninput: move |event| { app_state.write().receive_date = event.value(); },
                            }

                            label { class: "field-label", "Nota" }
                            input {
                                class: "text-input",
                                value: receive_note,
                                maxlength: "200",
                                oninput: move |event| { app_state.write().receive_note = event.value(); },
                            }

                            if let Some(message) = receive_feedback {
                                p { class: "feedback", "{message}" }
                            }
                            div { class: "row-buttons",
                                button {
                                    class: "chip grow",
                                    onclick: move |_| app_state.write().cancel_receive_income(),
                                    "Cancelar"
                                }
                                button {
                                    class: "primary grow",
                                    onclick: move |_| app_state.write().confirm_receive_income(),
                                    "Recibir"
                                }
                            }
                        }
                    }
                }
            }
            if let Some(data_url) = evidence {
                div { class: "overlay", role: "dialog", aria_label: "Evidencia del gasto",
                    div { class: "modal evidence-modal",
                        h3 { "Evidencia" }
                        img { class: "evidence-image", src: data_url, alt: "Imagen de evidencia adjunta al gasto" }
                        button {
                            class: "secondary wide",
                            onclick: move |_| app_state.write().close_evidence(),
                            "Cerrar"
                        }
                    }
                }
            }
            if show_whats_new && !locked {
                div { class: "overlay", role: "dialog", aria_label: "Novedades de la versión",
                    div { class: "modal",
                        h3 { "Novedades en v{platform::local_version().1}" }
                        p { class: "muted", "Esto es lo nuevo en esta actualización:" }
                        ul { class: "whats-new-list",
                            for item in crate::state::whats_new_items().iter() {
                                li { "{item}" }
                            }
                        }
                        button {
                            class: "primary wide",
                            onclick: move |_| app_state.write().dismiss_whats_new(),
                            "Entendido"
                        }
                    }
                }
            }
            if let Some(restore) = pending_restore.clone() {
                div { class: "overlay", role: "dialog", aria_label: "Restaurar copia de seguridad",
                    div { class: "modal",
                        h3 { "Restaurar copia de seguridad" }
                        if restore_phase == crate::state::RestorePhase::Confirm {
                            p { class: "muted", "Se encontró una copia válida. Revisá el contenido antes de continuar." }
                            div { class: "restore-summary",
                                p { strong { "Fecha: " } "{restore.exported_at}" }
                                p { strong { "Contenido: " } "{restore.summary}" }
                                p { class: "muted", "Cuentas: {restore.accounts} · Tarjetas: {restore.cards} · Gastos: {restore.expenses} · Ingresos: {restore.incomes}" }
                            }
                            p { class: "feedback", "Esto reemplazará TODOS los datos actuales. Si querés, exportá una copia antes." }
                            div { class: "row-buttons",
                                button {
                                    class: "chip grow",
                                    onclick: move |_| app_state.write().cancel_restore(),
                                    "Cancelar"
                                }
                                button {
                                    class: "primary grow",
                                    onclick: move |_| app_state.write().start_restore(),
                                    "Restaurar ahora"
                                }
                            }
                        } else if restore_phase == crate::state::RestorePhase::Running {
                            p { class: "muted", "Restaurando datos. No cierres la app." }
                            div { class: "progress",
                                div { class: "progress-bar indeterminate" }
                            }
                            ul { class: "restore-steps",
                                li { class: "done", "Copia validada" }
                                li { class: "active", "Reemplazando datos..." }
                                li { "Finalizando" }
                            }
                        } else if restore_phase == crate::state::RestorePhase::Done {
                            p { "Copia restaurada correctamente." }
                            button {
                                class: "primary wide",
                                onclick: move |_| app_state.write().cancel_restore(),
                                "Cerrar"
                            }
                        } else {
                            p { class: "feedback", "No se pudo restaurar la copia." }
                            div { class: "row-buttons",
                                button {
                                    class: "chip grow",
                                    onclick: move |_| app_state.write().cancel_restore(),
                                    "Cerrar"
                                }
                                button {
                                    class: "primary grow",
                                    onclick: move |_| app_state.write().start_restore(),
                                    "Reintentar"
                                }
                            }
                        }
                    }
                }
            }
            if locked {
                div { class: "overlay", role: "dialog", aria_label: "App bloqueada",
                    div { class: "modal lock-modal",
                        svg { class: "brand-mark", view_box: "0 0 256 256",
                            path { d: BRAND_SYMBOL_PATH, fill: "currentColor" }
                        }
                        h3 { "finanzasVZ" }
                        p { class: "muted", "Introduce tu PIN de 4 dígitos para continuar." }
                        input {
                            class: "text-input pin-input",
                            value: pin_input,
                            inputmode: "numeric",
                            r#type: "password",
                            maxlength: "4",
                            autofocus: true,
                            placeholder: "••••",
                            oninput: move |event| {
                                let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                                app_state.write().pin_input = digits;
                            },
                        }
                        if let Some(error) = pin_error {
                            p { class: "feedback", "{error}" }
                        }
                        button { class: "primary wide", onclick: move |_| app_state.write().unlock(),
                            "Desbloquear"
                        }
                        if biometric_unlock {
                            button {
                                class: "secondary wide spaced",
                                onclick: move |_| app_state.write().request_biometric("unlock"),
                                "Entrar con huella"
                            }
                        }
                    }
                }
            }
            MoreSheet {
                is_open: more_open,
                on_toggle: move |open| app_state.write().set_more_open(open),
                navigate: move |target| app_state.write().set_view(target),
                sections: vec![
                    ("Movimientos", vec![
                        ("Transferir", "transfer", "Entre tus cuentas", View::Transfer),
                        ("Recargar", "cash", "De cuenta a tarjeta", View::CardTopUp),
                        ("Compras", "shopping", "Lista de compras", View::ShoppingList),
                    ]),
                    ("Herramientas", vec![
                        ("Categorías", "categories", "Organizar tus gastos", View::Categories),
                        ("Tarjetas", "card", "Saldos y proveedores", View::Cards),
                        ("Buscar", "search", "Movimientos y montos", View::Search),
                    ]),
                ],
            }
            nav { class: "bottom-nav",
                Tab { target: View::Home, label: "Inicio", icon: "home", active: view == View::Home, app_state }
                Tab { target: View::Reports, label: "Reportes", icon: "reports", active: view == View::Reports, app_state }
                Tab { target: View::Payments, label: "Pagos", icon: "payments", active: view == View::Payments, app_state }
                Tab { target: View::Accounts, label: "Cuentas", icon: "transfer", active: view == View::Accounts, app_state }
                button {
                    class: if more_open { "tab more is-open" } else { "tab more" },
                    onclick: move |_| {
                        let new_val = !more_open;
                        app_state.write().set_more_open(new_val);
                    },
                    Icon { name: "add", class: "tab-icon" }
                    span { "Más" }
                }
            }
        }
    }
}

const BRAND_SYMBOL_PATH: &str = "M 58 136 H 90 A 14 14 0 0 1 104 150 V 202 A 14 14 0 0 1 90 216 H 58 A 14 14 0 0 1 44 202 V 150 A 14 14 0 0 1 58 136 Z M 118 96 H 150 A 14 14 0 0 1 164 110 V 202 A 14 14 0 0 1 150 216 H 118 A 14 14 0 0 1 104 202 V 110 A 14 14 0 0 1 118 96 Z M 178 76 H 210 A 14 14 0 0 1 224 90 V 202 A 14 14 0 0 1 210 216 H 178 A 14 14 0 0 1 164 202 V 90 A 14 14 0 0 1 178 76 Z M 192 18 L 226 74 L 158 74 Z";

const STYLES: &str = r#"
:root, .theme-dark {
  --bg: #0f1420; --text: #eef2fb; --muted: #93a0b8; --card: #161d2b; --border: #232d40;
  --input-bg: #0e1421; --input-border: #2b3752; --primary: #4f8cff; --primary-text: #fff;
  --accent: #2dd4a7; --link: #8fb4ff; --link-border: #2c4a86; --chip-bg: #0e1421;
  --chip-text: #c7d2e8; --chip-active-bg: #17294b; --nav-bg: #121826; --nav-border: #222b3d;
  --hero-start: #1b2a4a; --hero-end: #131a2b; --hero-border: #26385e;
  --secondary-bg: #17294b; --secondary-text: #dce8ff; --row-border: #212b3d;
  --toast-bg: #173b34; --toast-text: #d8fff2; --toast-border: #2dd4a7;
  --alert-bg: #3a2415; --alert-border: #8a5a24; --urgent: #ffb38a;
  --positive: #2dd4a7; --negative: #ff8a8a; --overlay: rgba(6, 10, 18, .92);
  --modal-bg: #161d2b; --bar-bg: #0e1421; --bar-start: #4f8cff; --bar-end: #2f5fb8;
  --evidence-bg: #0e1421; --file-border: #39517d; --file-active: #14213a;
  --shadow: rgba(0, 0, 0, .45);
}
.theme-light {
  --bg: #f7f9fd; --text: #16203a; --muted: #5c6b85; --card: #ffffff; --border: #dbe3f0;
  --input-bg: #f1f5fb; --input-border: #c4d0e4; --primary: #316cdb; --primary-text: #fff;
  --accent: #0f9d78; --link: #2358b8; --link-border: #a8c2ee; --chip-bg: #f1f5fb;
  --chip-text: #2a3852; --chip-active-bg: #dce8ff; --nav-bg: #ffffff; --nav-border: #dbe3f0;
  --hero-start: #dbe8ff; --hero-end: #eef4ff; --hero-border: #b9d0f5;
  --secondary-bg: #dce8ff; --secondary-text: #234a91; --row-border: #e6ebf3;
  --toast-bg: #d8fff2; --toast-text: #0c5c46; --toast-border: #0f9d78;
  --alert-bg: #fff2e5; --alert-border: #e0a35a; --urgent: #a85a13;
  --positive: #0f9d78; --negative: #c53d3d; --overlay: rgba(20, 30, 50, .55);
  --modal-bg: #ffffff; --bar-bg: #f1f5fb; --bar-start: #316cdb; --bar-end: #1e4fa3;
  --evidence-bg: #f1f5fb; --file-border: #9ab4e0; --file-active: #dce8ff;
  --shadow: rgba(30, 45, 75, .18);
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; height: 100%; overflow: hidden; background: var(--bg); color: var(--text);
  font-family: system-ui, -apple-system, "Segoe UI", sans-serif; }
.shell { height: 100dvh; min-height: 100dvh; display: flex; flex-direction: column;
  background: var(--bg); color: var(--text); }
.topbar { display: flex; align-items: center; justify-content: space-between;
  padding: calc(1.125rem + env(safe-area-inset-top)) 1.25rem .75rem; border-bottom: 1px solid var(--nav-border); }
.brand { display: flex; align-items: center; gap: .625rem; background: none; border: 0;
  color: inherit; padding: 0; cursor: pointer; text-align: left; }
.brand:hover { opacity: .85; }
.brand-mark { width: 1.75rem; height: 1.75rem; color: var(--accent); flex-shrink: 0; }
.topbar h1 { font-size: 1.25rem; margin: 0; letter-spacing: .03125rem; }
.brand-copy { display: flex; flex-direction: column; line-height: 1.1; }
.brand-version { font-size: .72rem; font-weight: 600; opacity: .85; }
.settings-button { display: grid; place-items: center; width: 2.25rem; height: 2.25rem;
  padding: 0; background: var(--chip-bg); border: 1px solid var(--input-border);
  border-radius: .625rem; cursor: pointer; }
.settings-button:active { border-color: var(--primary); background: var(--chip-active-bg); }
.settings-icon { width: 1.375rem; height: 1.375rem; }
.content { flex: 1; min-height: 0; overflow-y: auto; padding: 1rem; }
.page { display: flex; flex-direction: column; gap: 1rem; }
.hero { padding: 1.375rem; border-radius: 1.125rem;
  background: linear-gradient(135deg, var(--hero-start), var(--hero-end)); border: 1px solid var(--hero-border); }
.hero.compact { padding: 1.125rem 1.375rem; }
.hero .amount { font-size: 2.125rem; margin: .375rem 0 1rem; font-weight: 700; }
.muted { color: var(--muted); font-size: .8125rem; }
.date-hint { color: var(--muted); font-size: .75rem; margin: .375rem 0 0; }
.card { background: var(--card); border: 1px solid var(--border); border-radius: 1rem; padding: 1.125rem; }
.card h3 { margin: 0 0 .875rem; font-size: 1rem; }
.primary { background: var(--primary); color: var(--primary-text); border: 0; border-radius: .75rem;
  padding: .75rem 1.125rem; font-size: .9375rem; font-weight: 600; cursor: pointer; }
.primary.wide { width: 100%; margin-top: 1rem; }
.link { background: none; border: 0; color: var(--link); padding: .875rem 0 0; cursor: pointer; }
.spaced { margin-top: .875rem; }
.field-label { display: block; color: var(--muted); font-size: .8125rem; margin: 1rem 0 .4375rem; }
.amount-input { width: 100%; font-size: 1.875rem; font-weight: 700; color: var(--text);
  background: var(--input-bg); border: 1px solid var(--input-border);
  border-radius: .75rem; padding: .75rem .875rem; }
.text-input { width: 100%; color: var(--text); background: var(--input-bg);
  border: 1px solid var(--input-border); border-radius: .75rem; padding: .75rem .875rem; font-size: .9375rem; }
.category-grid { display: grid; grid-template-columns: repeat(2, 1fr); gap: .5rem; }
.chip { background: var(--chip-bg); color: var(--chip-text); border: 1px solid var(--input-border);
  border-radius: .75rem; padding: .6875rem; font-size: .875rem; cursor: pointer; text-align: left;
  display: flex; align-items: center; gap: .5rem; }
.chip.active { border-color: var(--primary); background: var(--chip-active-bg); color: var(--text); }
.chip.danger { border-color: var(--negative); color: var(--negative); font-weight: 600; }
.donut-wrap { width: 11.875rem; height: 11.875rem; margin: 0 auto .75rem; }
.legend { display: flex; flex-direction: column; gap: .5rem; }
.legend-row { display: flex; align-items: center; gap: .5625rem; font-size: .875rem; }
.dot { width: .6875rem; height: .6875rem; border-radius: 50%; display: inline-block; flex: none; }
.legend-name { flex: 1; }
.legend-value { color: var(--chip-text); font-variant-numeric: tabular-nums; }
.expense-row { display: flex; align-items: center; gap: .75rem; padding: .75rem 0;
  border-bottom: 1px solid var(--row-border); }
.expense-icon { width: 2.25rem; height: 2.25rem; display: grid; place-items: center;
  background: var(--input-bg); border-radius: .625rem; font-size: 1.125rem; flex: none; }
.expense-info { flex: 1; display: flex; flex-direction: column; gap: .125rem; min-width: 0; }
.expense-amount { font-variant-numeric: tabular-nums; font-weight: 600; flex: none; }
.expense-amounts { display: flex; flex-direction: column; align-items: flex-end; gap: .125rem; flex: none; }
.balance-after { font-size: .6875rem; white-space: nowrap; }
.expense-actions { display: flex; flex-direction: column; gap: .125rem; flex: none; }
.table-scroll { width: 100%; overflow-x: auto; border: 1px solid var(--row-border);
  border-radius: .75rem; }
.data-table { width: 100%; min-width: 46rem; border-collapse: collapse; font-size: .8125rem; }
.data-table th, .data-table td { padding: .5625rem .625rem; text-align: left;
  border-bottom: 1px solid var(--row-border); white-space: nowrap; }
.data-table th { color: var(--muted); font-weight: 600; background: var(--input-bg); }
.data-table tr:last-child td { border-bottom: 0; }
.data-table .num { text-align: right; font-variant-numeric: tabular-nums; font-weight: 600; }
.data-table .actions { display: flex; gap: .25rem; }
.data-table .table-note { color: var(--muted); font-size: .75rem; }
.category-row { display: flex; align-items: center; gap: .625rem; padding: .5625rem 0;
  border-bottom: 1px solid var(--row-border); }
.account-meta { display: flex; flex-direction: column; gap: .125rem; min-width: 0; }
.grow { flex: 1; }
.bars { display: flex; align-items: flex-end; gap: .5rem; height: 10rem; }
.bar-column { flex: 1; display: flex; flex-direction: column; align-items: center; gap: .375rem; }
.bar { width: 100%; background: linear-gradient(var(--bar-start), var(--bar-end));
  border-radius: .375rem .375rem 0 0; }
.bar-label { font-size: .6875rem; color: var(--muted); }
.feedback { color: var(--link); font-size: .8125rem; margin: .875rem 0 0; }
.toast { position: fixed; left: 50%; bottom: calc(5.25rem + env(safe-area-inset-bottom));
  transform: translateX(-50%); z-index: 20; background: var(--toast-bg); color: var(--toast-text);
  border: 1px solid var(--toast-border); border-radius: 999px; padding: .6875rem 1.25rem; font-size: .875rem;
  font-weight: 600; box-shadow: 0 .625rem 1.875rem var(--shadow); white-space: nowrap; }
.update-banner { position: fixed; left: 50%; transform: translateX(-50%); bottom: calc(5.25rem + env(safe-area-inset-bottom));
  width: max-content; max-width: calc(100% - 2rem); box-sizing: border-box; z-index: 19; background: var(--chip-active-bg); color: var(--link); border: 1px solid var(--link-border);
  border-radius: .875rem; padding: .75rem 1rem; font-size: .8125rem; font-weight: 600; text-align: center;
  box-shadow: 0 .625rem 1.875rem var(--shadow); cursor: pointer; white-space: normal; }
.bottom-nav { display: flex; border-top: 1px solid var(--nav-border); background: var(--nav-bg);
  padding-bottom: env(safe-area-inset-bottom); }
.file-drop { position: relative; display: flex; align-items: center; gap: .75rem;
  background: var(--input-bg); border: 1px dashed var(--file-border); border-radius: .875rem;
  padding: .8125rem .875rem; cursor: pointer; overflow: hidden; }
.file-drop:active { border-color: var(--primary); background: var(--file-active); }
.file-drop-icon { width: 2.5rem; height: 2.5rem; flex: none; display: grid; place-items: center;
  background: var(--chip-active-bg); border-radius: .75rem; font-size: 1.125rem; }
.file-drop-copy { display: flex; flex-direction: column; gap: .1875rem; }
.file-drop-copy strong { color: var(--text); font-size: .875rem; }
.file-drop-copy small { font-size: .75rem; }
.file-input-native { position: absolute; inset: 0; width: 100%; height: 100%;
  margin: 0; opacity: 0; cursor: pointer; }
.evidence-row { display: flex; align-items: center; gap: .625rem; margin-top: .5rem; font-size: .8125rem;
  background: var(--chip-active-bg); border: 1px solid var(--link-border); border-radius: .75rem; padding: .625rem .75rem; }
.update-advanced { margin-top: .5rem; }
.update-advanced summary { cursor: pointer; color: var(--link); font-size: .8125rem; font-weight: 600; }
.update-advanced .update-input { margin-top: .25rem; }
.update-input { width: 100%; color: var(--text); background: var(--input-bg); border: 1px solid var(--input-border);
  border-radius: .75rem; padding: .75rem .875rem; font-size: .875rem; }
.secondary { background: var(--secondary-bg); color: var(--secondary-text); border: 1px solid var(--link-border);
  border-radius: .75rem; padding: .6875rem 1rem; font-size: .875rem; font-weight: 600; cursor: pointer; }
.update-actions { display: flex; flex-direction: column; gap: .75rem; margin-top: .875rem; }
.update-status { color: var(--link); font-size: .8125rem; margin: 0; }
.progress-track { width: 100%; height: .625rem; background: var(--bar-bg); border: 1px solid var(--input-border);
  border-radius: 999px; overflow: hidden; }
.progress-fill { height: 100%; background: linear-gradient(90deg, var(--bar-start), var(--bar-end));
  border-radius: 999px; transition: width .2s ease; }
.progress-fill.indeterminate { width: 35% !important; animation: progress-slide 1.2s ease-in-out infinite; }
@keyframes progress-slide { 0% { transform: translateX(-110%); } 100% { transform: translateX(310%); } }
.tab { flex: 1; background: none; border: 0; color: var(--muted); padding: .5rem .0625rem .5625rem;
  display: flex; flex-direction: column; align-items: center; gap: .1875rem; font-size: .625rem;
  cursor: pointer; border-radius: .875rem; margin: .25rem .125rem; }
.tab.active { background: var(--chip-active-bg); color: var(--link); font-weight: 700; }
.tab-icon { width: 1.5rem; height: 1.5rem; }
.tab .tab-icon { opacity: .55; }
.tab.active .tab-icon { opacity: 1; }
.tab.more.is-open { background: var(--chip-active-bg); color: var(--primary); font-weight: 700; }
.tab.more.is-open .tab-icon { opacity: 1; }
.icon { width: 1.25rem; height: 1.25rem; display: block; flex: none; }
.row-icon { width: 1.875rem; height: 1.875rem; }
.chip-icon { width: 1.25rem; height: 1.25rem; }
.inline-icon { width: .8125rem; height: .8125rem; display: inline-block; vertical-align: -.125rem; margin-left: .25rem; }
.icon-button { background: none; border: 0; padding: .25rem; cursor: pointer;
  display: grid; place-items: center; color: var(--muted); }
.icon-button:hover { color: var(--text); }
.icon-button .icon { width: 1rem; height: 1rem; }
.alert { background: var(--alert-bg); border: 1px solid var(--alert-border); border-radius: 1rem; padding: .875rem 1rem; }
.alert-row { display: flex; justify-content: space-between; gap: .625rem; font-size: .8125rem; margin-top: .5rem; }
.urgent { color: var(--urgent); }
.secondary-amount { color: var(--link); font-size: 1rem; margin: -.5rem 0 1rem; }
.payment-row { display: flex; align-items: center; gap: .625rem; padding: .6875rem 0; border-bottom: 1px solid var(--row-border); flex-wrap: wrap; }
.payment-row .grow { display: flex; flex-direction: column; gap: .125rem; }
.row-buttons { display: flex; gap: .5rem; margin-top: .625rem; }
.stack-buttons { display: flex; flex-direction: column; gap: .5rem; }
.stack-buttons .wide { margin-top: 0; }
.row-buttons .chip { text-align: center; }
.primary.small { padding: .5rem .75rem; font-size: .8125rem; }
.link.small-link { padding: .375rem .25rem; }
.category-grid.two { grid-template-columns: repeat(2, 1fr); }
.summary-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: .5rem; margin: .875rem 0 1rem; }
.summary-grid > div { display: flex; flex-direction: column; gap: .25rem; background: var(--input-bg);
  border: 1px solid var(--input-border); border-radius: .75rem; padding: .625rem; }
.summary-grid strong { font-size: .875rem; font-variant-numeric: tabular-nums; }
.summary-rows { display: flex; flex-direction: column; gap: .5rem; margin: .875rem 0 1rem; }
.summary-row { display: flex; align-items: center; justify-content: space-between; gap: .75rem;
  background: var(--input-bg); border: 1px solid var(--input-border); border-radius: .75rem; padding: .6875rem .75rem; }
.summary-row-copy { min-width: 0; }
.summary-values { display: flex; flex-direction: column; align-items: flex-end; gap: .0625rem; flex: none; }
.summary-values strong { font-size: .9375rem; font-variant-numeric: tabular-nums; }
.summary-secondary { color: var(--link); font-size: .75rem; font-variant-numeric: tabular-nums; }
.balance-positive { color: var(--positive); }
.balance-negative { color: var(--negative); }
.secondary.wide { width: 100%; margin-top: 1rem; }
.subheading { color: var(--chip-text); font-size: .8125rem; margin: 1rem 0 .375rem; }
.theme-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .75rem; }
.theme-card { position: relative; display: flex; flex-direction: column; gap: .5rem; text-align: left;
  background: var(--input-bg); color: var(--text); border: 1px solid var(--input-border);
  border-radius: .875rem; padding: .75rem; }
.theme-card.active { border-color: var(--primary); background: var(--chip-active-bg); }
.theme-card-main { background: none; border: 0; color: inherit; padding: 0; margin: 0; text-align: left;
  display: flex; flex-direction: column; gap: .625rem; cursor: pointer; width: 100%; }
.theme-preview { display: grid; grid-template-columns: repeat(4, 1fr); gap: .375rem; }
.theme-preview.small { width: 8rem; flex: none; }
.theme-swatch { height: 1.75rem; border-radius: .5rem; border: 1px solid rgba(127,127,127,.25); }
.theme-meta { display: flex; flex-direction: column; gap: .125rem; }
.theme-meta strong { font-size: .875rem; }
.theme-meta small { font-size: .75rem; line-height: 1.3; }
.theme-badge { position: absolute; top: .625rem; right: .625rem; font-size: .6875rem; font-weight: 700;
  color: var(--primary-text); background: var(--primary); border-radius: 999px; padding: .125rem .5rem; }
.theme-remove { align-self: flex-start; background: none; border: 1px solid var(--negative); color: var(--negative);
  border-radius: .625rem; padding: .3rem .625rem; font-size: .75rem; cursor: pointer; }
.theme-catalog { display: flex; flex-direction: column; gap: .625rem; margin-top: .75rem; }
.theme-catalog-row { display: flex; align-items: center; gap: .75rem; padding: .625rem 0; border-bottom: 1px solid var(--row-border); }
.theme-catalog-row .grow { display: flex; flex-direction: column; gap: .125rem; }
a.secondary { text-decoration: none; display: inline-flex; align-items: center; justify-content: center; }
@media (max-width: 420px) { .theme-grid { grid-template-columns: 1fr; } }
.date-range { display: grid; grid-template-columns: 1fr 1fr; gap: .625rem; }
.backup-json { resize: vertical; font-family: ui-monospace, monospace; font-size: .75rem; }
.overlay { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center;
  background: var(--overlay); padding: 1.25rem; }

/* ========== PANEL INFERIOR «MÁS» ========== */
.sheet-overlay {
  position: fixed; inset: 0; z-index: 60; background: var(--overlay);
  opacity: 0; pointer-events: none; transition: opacity .25s ease;
}
.sheet-overlay.open { opacity: 1; pointer-events: auto; }
.sheet {
  position: fixed; left: 0; right: 0; bottom: 0; z-index: 61;
  background: var(--card); border-top: 1px solid var(--border);
  border-radius: 1.25rem 1.25rem 0 0;
  padding: .75rem 1.25rem calc(1.125rem + env(safe-area-inset-bottom));
  box-shadow: 0 -1rem 2.5rem var(--shadow);
  max-height: 78dvh; overflow-y: auto;
  transform: translateY(110%);
  transition: transform .28s cubic-bezier(.22, 1, .36, 1);
}
.sheet.open { transform: translateY(0); }
.sheet-handle { width: 2.5rem; height: .25rem; border-radius: 999px;
  background: var(--input-border); margin: 0 auto .75rem; }
.sheet-title { margin: 0 0 .75rem; font-size: 1.0625rem; }
.sheet-section + .sheet-section { margin-top: .5rem; }
.sheet-section-label {
  color: var(--muted); font-size: .6875rem; font-weight: 700;
  text-transform: uppercase; letter-spacing: .0625rem; margin: 0 0 .25rem;
}
.sheet-item {
  display: flex; align-items: center; gap: .75rem; width: 100%;
  background: none; border: 0; border-radius: .75rem;
  padding: .625rem .375rem; cursor: pointer; color: var(--text); text-align: left;
}
.sheet-item:active { background: var(--chip-active-bg); }
.sheet-item-icon { width: 1.75rem; height: 1.75rem; display: block; flex: none; }
.sheet-item-copy { flex: 1; display: flex; flex-direction: column; gap: .0625rem; min-width: 0; }
.sheet-item-copy strong { font-size: .9375rem; font-weight: 600; }
.sheet-item-copy small { font-size: .75rem; }
.sheet-chevron {
  width: .5rem; height: .5rem; flex: none; margin-right: .25rem;
  border-right: .125rem solid var(--muted); border-bottom: .125rem solid var(--muted);
  transform: rotate(-45deg);
}
.tab.more .tab-icon { transition: transform .25s ease; }
.tab.more.is-open .tab-icon { transform: rotate(45deg); }
.modal { width: min(26.25rem, 100%); background: var(--modal-bg); border: 1px solid var(--input-border);
  border-radius: 1.125rem; padding: 1.375rem; box-shadow: 0 1.5rem 3.75rem var(--shadow); }
.modal h3 { margin: .5rem 0; font-size: 1.125rem; }
.modal-body { max-height: 70dvh; overflow-y: auto; padding-top: .5rem; }
.lock-modal { text-align: center; }
.lock-modal .brand-mark { width: 2.75rem; height: 2.75rem; margin: 0 auto; }
.pin-input { text-align: center; letter-spacing: .5rem; font-size: 1.375rem; }
.evidence-modal .evidence-image { width: 100%; max-height: 65dvh; object-fit: contain;
  border-radius: .75rem; background: var(--evidence-bg); margin: .375rem 0 .25rem; }

.whats-new-list { margin: .5rem 0 1rem; padding-left: 1.1rem; color: var(--text); }
.whats-new-list li { margin: .45rem 0; line-height: 1.35; }
.restore-summary { background: var(--bg); border: 1px solid var(--line); border-radius: .75rem; padding: .75rem .9rem; margin: .75rem 0; }
.restore-summary p { margin: .25rem 0; }
.progress { width: 100%; height: .7rem; background: var(--bar-bg); border-radius: 999px; overflow: hidden; margin: .9rem 0; border: 1px solid var(--line); }
.progress-bar { height: 100%; background: linear-gradient(90deg, var(--bar-start), var(--bar-end)); border-radius: 999px; }
.progress-bar.indeterminate { width: 45%; animation: fvz-progress 1.1s ease-in-out infinite; }
@keyframes fvz-progress { 0% { transform: translateX(-120%); } 100% { transform: translateX(260%); } }
.restore-steps { margin: .5rem 0 0; padding-left: 1.1rem; color: var(--muted); }
.restore-steps li { margin: .35rem 0; }
.restore-steps li.done { color: #68d391; }
.restore-steps li.active { color: var(--text); font-weight: 700; }
"#;
