use dioxus::prelude::*;
use finance_core::{AccountId, TransferId, format_cents_input};

use crate::{
    components::icon::Icon,
    state::{AppState, EntryCurrency, View, raw_digits_from_input},
};

#[derive(Props, Clone, PartialEq)]
pub struct TransferProps {
    pub state: Signal<AppState>,
}

/// Fila precargada del historial de transferencias.
struct TransferRow {
    id: i64,
    route: String,
    note: Option<String>,
    amount: String,
    converted: Option<String>,
}

#[component]
pub fn Transfer(props: TransferProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let feedback = snapshot.feedback.clone();
    let editing = snapshot.editing_transfer.is_some();
    let accounts_list: Vec<(i64, String)> = snapshot
        .accounts
        .iter()
        .filter(|a| a.is_active)
        .map(|account| (account.id.get(), account.name.clone()))
        .collect();
    let accounts_ref = &accounts_list;
    let from_selected = snapshot.transfer_from_account;
    let to_selected = snapshot.transfer_to_account;
    let amount = snapshot.transfer_amount.clone();
    let currency = snapshot.transfer_currency;
    let transfer_date = snapshot.transfer_date.clone();

    // ── Historial por día: precalcular todo antes del RSX ──
    let history: Vec<(String, Vec<TransferRow>)> = snapshot
        .transfers_by_day()
        .into_iter()
        .map(|(day, transfers)| {
            let rows: Vec<TransferRow> = transfers
                .iter()
                .map(|transfer| {
                    let (amount_display, converted) = snapshot.transfer_amount_display(transfer);
                    TransferRow {
                        id: transfer.id.get(),
                        route: format!(
                            "{} → {}",
                            snapshot.account_name(transfer.from_account_id),
                            snapshot.account_name(transfer.to_account_id)
                        ),
                        note: transfer.note.clone(),
                        amount: amount_display,
                        converted,
                    }
                })
                .collect();
            (day, rows)
        })
        .collect();
    let has_accounts = accounts_list.len() >= 2;
    drop(snapshot);

    let mut show_modal = use_signal(|| false);
    // El modal también se abre al llegar con una transferencia en edición
    // (desde Actividad); al montar con edición, se recordó en esta señal.
    let mut opened_from_activity = use_signal(|| editing);
    let modal_open = show_modal() || editing;

    let currency_label = if currency == EntryCurrency::Ves {
        "Bs"
    } else {
        "USD"
    };

    let title = if editing {
        "Editar transferencia"
    } else {
        "Nueva transferencia"
    };
    let action_label = if editing {
        "Guardar cambios"
    } else {
        "Transferir"
    };

    rsx! {
        div { class: "page",
            // ── Botón principal (ancho completo) ──
            div { class: "stack-buttons",
                button {
                    class: "primary wide",
                    onclick: move |_| {
                        state.write().feedback = None;
                        show_modal.set(true);
                    },
                    "Registrar transferencia"
                }
            }

            div { class: "card",
                h3 { "Transferencias" }
                p { class: "muted",
                    "Mueve dinero de una cuenta propia a otra. No se registra como gasto."
                }
                if history.is_empty() {
                    p { class: "muted", "Todavía no hay transferencias registradas." }
                }
                if !modal_open {
                    if let Some(message) = &feedback {
                        p { class: "feedback", "{message}" }
                    }
                }
            }

            // ── Historial por día ──
            for (day, rows) in history {
                div { class: "card",
                    h3 { "{day}" }
                    for row in rows {
                        div { class: "expense-row activity-row",
                            div { class: "expense-icon",
                                Icon { name: "transfer", class: "row-icon" }
                            }
                            div { class: "expense-info",
                                strong { "{row.route}" }
                                if let Some(note) = &row.note {
                                    small { class: "muted", "{note}" }
                                }
                            }
                            div { class: "expense-amounts",
                                span { class: "expense-amount", "{row.amount}" }
                                if let Some(converted) = &row.converted {
                                    small { class: "muted", "({converted})" }
                                }
                            }
                            div { class: "expense-actions",
                                button {
                                    class: "icon-button",
                                    aria_label: "Editar transferencia",
                                    onclick: move |_| {
                                        state.write().begin_edit_transfer(TransferId::new(row.id));
                                        show_modal.set(true);
                                    },
                                    Icon { name: "edit", class: "icon" }
                                }
                                button {
                                    class: "icon-button",
                                    aria_label: "Eliminar transferencia",
                                    onclick: move |_| {
                                        state.write().request_remove_transfer(TransferId::new(row.id));
                                    },
                                    Icon { name: "delete", class: "icon" }
                                }
                            }
                        }
                    }
                }
            }

            // ── Modal: transferencia ──
            if modal_open {
                div { class: "overlay", role: "dialog", aria_label: "{title}",
                    div { class: "modal",
                        h3 { "{title}" }

                        div { class: "modal-body",
                            if !has_accounts {
                                p { class: "muted", "Primero crea al menos dos cuentas bancarias." }
                            } else {
                                label { class: "field-label", "Cuenta de origen" }
                                select {
                                    class: "text-input",
                                    value: from_selected.map(|id| id.get().to_string()).unwrap_or_default(),
                                    onchange: move |event| {
                                        state.write().transfer_from_account =
                                            event.value().parse::<i64>().ok().map(AccountId::new);
                                    },
                                    option { value: "", "Selecciona una cuenta" }
                                    for (id, name) in accounts_ref {
                                        option { value: "{id}", "{name}" }
                                    }
                                }
                                label { class: "field-label", "Cuenta de destino" }
                                select {
                                    class: "text-input",
                                    value: to_selected.map(|id| id.get().to_string()).unwrap_or_default(),
                                    onchange: move |event| {
                                        state.write().transfer_to_account =
                                            event.value().parse::<i64>().ok().map(AccountId::new);
                                    },
                                    option { value: "", "Selecciona una cuenta" }
                                    for (id, name) in accounts_ref {
                                        option { value: "{id}", "{name}" }
                                    }
                                }
                                label { class: "field-label", "Importe ({currency_label})" }
                                input {
                                    class: "text-input",
                                    value: format_cents_input(&amount, currency.code()),
                                    inputmode: "decimal",
                                    placeholder: "2400.00",
                                    oninput: move |event| { state.write().transfer_amount = raw_digits_from_input(&event.value()); },
                                }
                                label { class: "field-label", "Moneda" }
                                select {
                                    class: "text-input",
                                    value: if currency == EntryCurrency::Ves { "VES" } else { "USD" },
                                    onchange: move |event| {
                                        state.write().transfer_currency = match event.value().as_str() {
                                            "VES" => EntryCurrency::Ves,
                                            _ => EntryCurrency::Usd,
                                        };
                                    },
                                    option { value: "USD", "USD" }
                                    option { value: "VES", "Bs" }
                                }
                                label { class: "field-label", "Fecha" }
                                input {
                                    class: "text-input",
                                    value: "{transfer_date}",
                                    r#type: "date",
                                    oninput: move |event| { state.write().transfer_date = event.value(); },
                                }
                            }
                            if let Some(message) = &feedback {
                                p { class: "feedback", "{message}" }
                            }
                            button {
                                class: "primary wide",
                                onclick: move |_| {
                                    if state.write().confirm_transfer() {
                                        show_modal.set(false);
                                        opened_from_activity.set(false);
                                    }
                                },
                                "{action_label}"
                            }
                            button {
                                class: "secondary wide",
                                onclick: move |_| {
                                    state.write().cancel_transfer();
                                    show_modal.set(false);
                                    if opened_from_activity() {
                                        opened_from_activity.set(false);
                                        state.write().set_view(View::Activity);
                                    }
                                },
                                "Cancelar"
                            }
                        }
                    }
                }
            }
        }
    }
}
