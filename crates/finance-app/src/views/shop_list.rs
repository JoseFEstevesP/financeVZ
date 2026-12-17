use chrono::Local;
use dioxus::prelude::*;
use finance_core::{format_cents_input, format_money};

use crate::state::{AppState, EntryCurrency, money_usd};

#[component]
pub fn ShoppingList(props: ShoppingListProps) -> Element {
    #[derive(Props, Clone, PartialEq)]
    struct ShoppingListProps {
        pub state: Signal<AppState>,
    }

    let ShoppingListProps { state } = props;
    let mut state = state;
    let snapshot = state.read();
    let items: Vec<crate::state::ShoppingItem> = snapshot.shopping_items.clone();
    let shopping_currency = snapshot.shopping_currency;
    let shopping_item_name = snapshot.shopping_item_name.clone();
    let shopping_item_quantity = snapshot.shopping_item_quantity.clone();
    let feedback = snapshot.feedback.clone();
    drop(snapshot);

    let pending_items: Vec<_> = items.iter().filter(|i| !i.bought).collect();
    let bought_items: Vec<_> = items.iter().filter(|i| i.bought && i.price_cents.is_some()).collect();
    let total_cents: i64 = bought_items.iter().map(|i| i.total_cents()).sum();
    let can_register = !bought_items.is_empty();

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Lista de compras" }
                p { class: "muted",
                    "Agregá los productos que necesitás comprar. Al marcar uno como comprado y ponerle precio, se descuenta de la lista."
                }

                label { class: "field-label", "Moneda de la lista" }
                div { class: "category-grid two",
                    button {
                        class: if shopping_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                        onclick: move |_| state.write().shopping_currency = EntryCurrency::Usd,
                        "USD"
                    }
                    button {
                        class: if shopping_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                        onclick: move |_| state.write().shopping_currency = EntryCurrency::Ves,
                        "Bs"
                    }
                }

                label { class: "field-label", "Producto" }
                div { class: "row-buttons",
                    input {
                        class: "text-input",
                        value: "{shopping_item_name}",
                        placeholder: "Ej. Leche, pan, arroz",
                        oninput: move |event| {
                            state.write().shopping_item_name = event.value();
                        },
                    }
                    input {
                        class: "text-input",
                        value: "{shopping_item_quantity}",
                        placeholder: "Cant.",
                        oninput: move |event| {
                            state.write().shopping_item_quantity = event.value();
                        },
                    }
                    button {
                        class: "primary",
                        onclick: move |_| state.write().add_shopping_item(),
                        "Agregar"
                    }
                }

                if let Some(message) = feedback.clone() {
                    p { class: "feedback", "{message}" }
                }

                if !pending_items.is_empty() {
                    h4 { "Pendientes de compra" }
                    for item in pending_items {
                        div { class: "expense-row activity-row",
                            div { class: "expense-info",
                                strong { "{item.name}" }
                                if !item.quantity.is_empty() {
                                    small { class: "muted", "Cant.: {item.quantity}" }
                                }
                                label { class: "field-label", "Precio ({shopping_currency.label()})" }
                                input {
                                    class: "text-input",
                                    value: if let Some(p) = item.price_cents {
                                        format_cents_input(&p, shopping_currency.code())
                                    } else {
                                        String::new()
                                    },
                                    placeholder: "0.00",
                                    inputmode: "numeric",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().edit_shopping_item_price(item.id, digits);
                                    },
                                }
                                label { class: "field-label", "IVA opcional ({shopping_currency.label()})" }
                                input {
                                    class: "text-input",
                                    value: if let Some(iva) = item.iva_cents {
                                        format_cents_input(&iva, shopping_currency.code())
                                    } else {
                                        String::new()
                                    },
                                    placeholder: "0.00",
                                    inputmode: "numeric",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().edit_shopping_item_iva(item.id, digits);
                                    },
                                }
                                label { class: "field-label", "Fecha de compra" }
                                input {
                                    class: "text-input",
                                    r#type: "date",
                                    value: item.bought_date.clone().unwrap_or_default(),
                                    oninput: move |event| {
                                        state.write().set_shopping_item_date(item.id, event.value());
                                    },
                                }
                                div { class: "expense-actions",
                                    button {
                                        class: "icon-button",
                                        aria_label: "Marcar como comprado",
                                        onclick: move |_| state.write().toggle_shopping_item_bought(item.id),
                                        Icon { name: if item.bought { "close" } else { "income" }, class: "icon" }
                                    }
                                    button {
                                        class: "icon-button",
                                        aria_label: "Eliminar",
                                        onclick: move |_| state.write().remove_shopping_item(item.id),
                                        Icon { name: "close", class: "icon" }
                                    }
                                }
                            }
                        }
                    }
                }

                if !bought_items.is_empty() {
                    h4 { "Comprados (listos para registrar)" }
                    for item in bought_items {
                        div { class: "expense-row activity-row",
                            div { class: "expense-info",
                                strong { "{item.name}" }
                                small { class: "muted",
                                    "Total: {format_money(item.total_cents(), &finance_core::Currency::new(shopping_currency.code()).unwrap_or(finance_core::Currency::new(\"USD\").unwrap()))}"
                                }
                                if !item.quantity.is_empty() {
                                    small { class: "muted", "Cant.: {item.quantity}" }
                                }
                                if let Some(iva) = item.iva_cents {
                                    if iva > 0 {
                                        small { class: "muted", "IVA: {format_money(iva, &finance_core::Currency::new(shopping_currency.code()).unwrap_or(finance_core::Currency::new(\"USD\").unwrap()))}" }
                                    }
                                }
                                if let Some(date) = &item.bought_date {
                                    small { class: "muted", "Fecha: {date}" }
                                }
                                div { class: "expense-actions",
                                    button {
                                        class: "icon-button",
                                        aria_label: "Marcar como pendiente",
                                        onclick: move |_| state.write().toggle_shopping_item_bought(item.id),
                                        Icon { name: "close", class: "icon" }
                                    }
                                    button {
                                        class: "icon-button",
                                        aria_label: "Eliminar",
                                        onclick: move |_| state.write().remove_shopping_item(item.id),
                                        Icon { name: "close", class: "icon" }
                                    }
                                }
                            }
                        }
                    }
                    p { class: "muted", "Total comprados: {format_money(total_cents, &finance_core::Currency::new(shopping_currency.code()).unwrap_or(finance_core::Currency::new(\"USD\").unwrap()))}" }

                    button {
                        class: "primary wide",
                        disabled: !can_register,
                        onclick: move |_| state.write().confirm_shopping_purchase(),
                        "Registrar compras en gastos"
                    }
                }

                if items.is_empty() {
                    p { class: "muted", "No hay productos en la lista. Agregá tu primero arriba." }
                }
            }
        }
    }
}
