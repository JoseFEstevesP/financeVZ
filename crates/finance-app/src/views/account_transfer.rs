use dioxus::prelude::*;
use finance_core::{AccountId, format_cents_input};

use crate::state::{AppState, EntryCurrency, raw_digits_from_input};

#[derive(Props, Clone, PartialEq)]
pub struct TransferProps {
    pub state: Signal<AppState>,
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
    let editing_id = snapshot.editing_transfer;
    drop(snapshot);

    let currency_label = if currency == EntryCurrency::Ves {
        "Bs"
    } else {
        "USD"
    };

    let title = if editing {
        "Editar transferencia"
    } else {
        "Transferencia entre cuentas"
    };
    let action_label = if editing {
        "Guardar cambios"
    } else {
        "Transferir"
    };

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "{title}" }
                p { class: "muted",
                    "Mueve dinero de una cuenta propia a otra. No se registra como gasto."
                }
                if accounts_list.is_empty() {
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
                    if let Some(message) = feedback.clone() {
                        p { class: "feedback", "{message}" }
                    }
                    button {
                        class: "primary wide",
                        disabled: from_selected.is_none() || to_selected.is_none(),
                        onclick: move |_| state.write().confirm_transfer(),
                        "{action_label}"
                    }
                    button {
                        class: "secondary wide",
                        onclick: move |_| {
                            state.write().cancel_transfer();
                            if let Some(id) = editing_id {
                                // Volver a la vista de actividad tras cancelar una edición.
                                let _ = id;
                            }
                        },
                        "Cancelar"
                    }
                }
            }
        }
    }
}
