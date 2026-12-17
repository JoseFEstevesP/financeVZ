use dioxus::prelude::*;

use crate::{
    components::icon::Icon,
    state::{AppState, money_usd},
};

#[derive(Props, Clone, PartialEq)]
pub struct ShoppingListProps {
    pub state: Signal<AppState>,
}

#[component]
pub fn ShoppingList(props: ShoppingListProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let items = snapshot.shopping_items.clone();
    let name = snapshot.shopping_item_name.clone();
    let quantity = snapshot.shopping_item_quantity.clone();
    let total = snapshot.shopping_total_cents();
    let pending = snapshot.shopping_pending_count();
    let feedback = snapshot.feedback.clone();
    drop(snapshot);

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Lista de compras" }
                p { class: "muted",
                    "Anotá lo que necesitás comprar. Cuando lo compres, poné el precio de cada cosa y al final ingresá todo en gastos."
                }

                label { class: "field-label", "Producto" }
                input {
                    class: "text-input",
                    value: name,
                    placeholder: "Ej. Leche, pan, papel",
                    maxlength: "60",
                    oninput: move |event| { state.write().shopping_item_name = event.value(); },
                }
                label { class: "field-label", "Cantidad (opcional)" }
                input {
                    class: "text-input",
                    value: quantity,
                    placeholder: "Ej. 2 unidades, 1 litro",
                    maxlength: "40",
                    oninput: move |event| { state.write().shopping_item_quantity = event.value(); },
                }
                button {
                    class: "primary wide",
                    onclick: move |_| state.write().add_shopping_item(),
                    "+ Agregar producto"
                }

                if items.is_empty() {
                    p { class: "muted", "La lista está vacía." }
                } else {
                    div { class: "shopping-list",
                        for item in items {
                            div { class: "shopping-row",
                                div { class: "grow",
                                    strong { "{item.name}" }
                                    if !item.quantity.is_empty() {
                                        small { class: "muted", "· {item.quantity}" }
                                    }
                                    { match item.price_cents {
                                        Some(cents) => rsx! { span { class: "muted", "{money_usd(cents)}" } },
                                        None => rsx! { span { class: "muted pending-price", "sin precio" } },
                                    } }
                                }
                                if item.price_cents.is_none() {
                                    input {
                                        class: "amount-input small-amount",
                                        placeholder: "0.00",
                                        inputmode: "numeric",
                                        oninput: move |event| {
                                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                            state.write().edit_shopping_item_price(item.id, digits);
                                        },
                                    }
                                } else {
                                    button {
                                        class: "icon-button small",
                                        aria_label: "Quitar precio",
                                        onclick: move |_| state.write().edit_shopping_item_price(item.id, String::new()),
                                        Icon { name: "close", class: "icon" }
                                    }
                                }
                                button {
                                    class: "icon-button danger small",
                                    aria_label: "Eliminar producto",
                                    onclick: move |_| state.write().remove_shopping_item(item.id),
                                    Icon { name: "close", class: "icon" }
                                }
                            }
                        }
                    }
                    p { class: "muted", "Total estimado: {money_usd(total)}" }
                    if pending > 0 {
                        p { class: "muted alert", "Faltan {pending} producto(s) por poner precio." }
                    }
                    button {
                        class: if pending > 0 { "secondary wide spaced" } else { "primary wide" },
                        disabled: pending > 0,
                        onclick: move |_| state.write().confirm_shopping_purchase(),
                        "Ingresar compras en gastos"
                    }
                }

                if let Some(message) = feedback {
                    p { class: "feedback", "{message}" }
                }
            }
        }
    }
}
