use chrono::{Local, NaiveDate};
use dioxus::prelude::*;
use finance_core::{PaymentMethod, format_cents_input, format_rate};

use crate::{
    components::icon::{Icon, icon_for_category},
    state::{AppState, EntryCurrency, money_usd, money_ves},
};

#[derive(Props, Clone, PartialEq)]
pub struct PaymentEntryProps {
    pub state: Signal<AppState>,
}

#[derive(Props, Clone, PartialEq)]
struct PaymentChipProps {
    id: finance_core::CategoryId,
    icon: &'static str,
    label: String,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn PaymentChip(props: PaymentChipProps) -> Element {
    let mut state = props.state;
    let id = props.id;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().payment_category_id = Some(id); },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{props.label}" }
        }
    }
}

/// Datos precargados para una fila del historial de pagos por día.
struct PaymentRow {
    name: String,
    amount_usd: String,
    converted: Option<String>,
    kind: String,
    time: String,
}

/// Vista de Pagos: botón Registrar que abre un modal con el formulario,
/// y debajo una tabla con los pagos registrados por día (historial).
#[component]
pub fn PaymentEntry(props: PaymentEntryProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let show_modal = snapshot.show_payment_modal;

    // ── Historial por día: precalcular todo antes del RSX ──
    let payments_by_day = snapshot.payments_by_day();
    let payment_days: Vec<(String, Vec<PaymentRow>, i64)> = payments_by_day
        .into_iter()
        .map(|(day, payments)| {
            let total: i64 = payments.iter().map(|e| e.amount.cents()).sum();
            let rows: Vec<PaymentRow> = payments
                .into_iter()
                .map(|payment| {
                    let rate = payment.due_date.and_then(|d| snapshot.rate_value_for(d));
                    let converted = rate.map(|r| money_ves(payment.amount.cents(), r));
                    let kind_label = match payment.kind {
                        finance_core::RecurringKind::Payment => "Pago",
                        finance_core::RecurringKind::Expense => "Gasto recurrente",
                    };
                    PaymentRow {
                        name: payment.name.clone(),
                        amount_usd: money_usd(payment.amount.cents()),
                        converted: converted.flatten(),
                        kind: kind_label.to_owned(),
                        time: payment
                            .due_date
                            .map(|d| d.format("%d/%m/%Y").to_string())
                            .unwrap_or_else(|| "--/--/----".to_owned()),
                    }
                })
                .collect();
            (day, rows, total)
        })
        .collect();
    drop(snapshot);

    // ── Valores iniciales del modal (precalcular antes del RSX) ──
    let (
        entry_currency,
        amount_display,
        selected_category,
        payment_date,
        rate_display,
        day_naive,
        history_rate,
        rate_input_empty,
        note,
        evidence_name,
        feedback,
    ) = {
        let s = state.read();
        (
            s.entry_currency,
            format_cents_input(&s.payment_amount, s.entry_currency.code()),
            s.payment_category_id,
            s.payment_date.clone(),
            format_cents_input(&s.expense_rate_input, "VES"),
            NaiveDate::parse_from_str(&s.payment_date, "%Y-%m-%d")
                .unwrap_or_else(|_| Local::now().date_naive()),
            s.rate_value_for(
                NaiveDate::parse_from_str(&s.payment_date, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive()),
            )
            .unwrap_or(0),
            s.expense_rate_input.is_empty(),
            s.payment_note.clone(),
            s.evidence_name.clone(),
            s.feedback.clone(),
        )
    };

    let chips: Vec<PaymentChipProps> = {
        let s = state.read();
        s.categories
            .iter()
            .map(|category| PaymentChipProps {
                id: category.id,
                icon: icon_for_category(&category.name, category.icon.as_deref()),
                label: category.name.clone(),
                active: selected_category == Some(category.id),
                state,
            })
            .collect()
    };

    let methods = [
        PaymentMethod::Cash,
        PaymentMethod::Transfer,
        PaymentMethod::Cashea,
        PaymentMethod::CreditCard,
        PaymentMethod::Other,
    ];
    let selected_method = {
        let s = state.read();
        s.payment_method
    };

    rsx! {
        div { class: "page",
            button {
                class: "primary wide",
                onclick: move |_| state.write().open_payment_modal(),
                "Registrar pago"
            }

            if payment_days.is_empty() {
                div { class: "card",
                    p { class: "muted", "Todavía no hay pagos registrados." }
                }
            } else {
                for (day, rows, total_day_cents) in payment_days {
                    div { class: "card",
                        h3 { "{day}" }
                        for row in rows {
                            div { class: "expense-row",
                                div { class: "expense-icon",
                                    Icon { name: icon_for_category(&row.name, None), class: "row-icon" }
                                }
                                div { class: "expense-info",
                                    strong { "{row.name}" }
                                    small { class: "muted", "{row.kind}" }
                                }
                                div { class: "expense-amounts",
                                    span { class: "expense-amount", "{row.amount_usd}" }
                                    if let Some(converted) = &row.converted {
                                        small { class: "muted", "({converted})" }
                                    }
                                }
                                small { class: "muted", "{row.time}" }
                            }
                        }
                        div { class: "muted", "Total del día: {money_usd(total_day_cents)}" }
                    }
                }
            }

            // ── Modal: formulario de pago ──
            if show_modal {
                div { class: "overlay", role: "dialog", aria_label: "Registrar pago",
                    div { class: "modal",
                        h3 { "Registrar pago" }

                        div { class: "modal-body",
                            // 1. Moneda
                            label { class: "field-label", "Moneda" }
                            div { class: "category-grid two",
                                button {
                                    class: if entry_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().entry_currency = EntryCurrency::Usd,
                                    "USD"
                                }
                                button {
                                    class: if entry_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().entry_currency = EntryCurrency::Ves,
                                    "Bs"
                                }
                            }

                            // 2. Importe
                            label { class: "field-label", "Importe ({entry_currency.label()})" }
                            input {
                                class: "amount-input",
                                value: amount_display,
                                inputmode: "numeric",
                                placeholder: "0.00",
                                oninput: move |event| {
                                    let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                    state.write().payment_amount = digits;
                                },
                            }

                            // 3. Tipo de movimiento
                            label { class: "field-label", "Tipo de movimiento" }
                            div { class: "category-grid two",
                                for method in methods {
                                    button {
                                        class: if selected_method == method { "chip active" } else { "chip" },
                                        onclick: move |_| {
                                            state.write().payment_method = method;
                                        },
                                        Icon { name: match method {
                                            PaymentMethod::Cashea => "cashea",
                                            PaymentMethod::Transfer => "transfer",
                                            PaymentMethod::Cash => "cash",
                                            PaymentMethod::CreditCard => "card",
                                            PaymentMethod::Other => "other",
                                        }, class: "chip-icon" }
                                        span { "{method.label()}" }
                                    }
                                }
                            }

                            // 4. Categoría
                            label { class: "field-label", "Categoría" }
                            div { class: "category-grid",
                                for chip in chips {
                                    PaymentChip { ..chip }
                                }
                            }

                            // 5. Fecha del pago
                            label { class: "field-label", "Fecha del pago" }
                            input {
                                class: "text-input",
                                r#type: "date",
                                value: payment_date,
                                oninput: move |event| { state.write().payment_date = event.value(); },
                            }

                            // 6. Tasa del dólar | botón actualizar
                            label { class: "field-label", "Tasa del dólar (Bs por USD)" }
                            div { class: "category-grid two",
                                input {
                                    class: "text-input",
                                    value: rate_display,
                                    inputmode: "numeric",
                                    placeholder: if history_rate > 0 {
                                        format!("Automática: {}", format_rate(history_rate))
                                    } else {
                                        "Ej. 857,89".to_owned()
                                    },
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().expense_rate_input = digits;
                                    },
                                }
                                button {
                                    class: "secondary",
                                    onclick: move |_| {
                                        let mut s = state.write();
                                        s.expense_rate_input.clear();
                                        if let Some(rate) = s.rate_value_for(day_naive) {
                                            s.expense_rate_input = rate.to_string();
                                        }
                                    },
                                    "Actualizar tasa"
                                }
                            }
                            if !rate_input_empty {
                                button { class: "link small-link", onclick: move |_| state.write().expense_rate_input.clear(),
                                    "Usar tasa automática"
                                }
                            }

                            // 7. Nota
                            label { class: "field-label", "Nota (opcional)" }
                            input {
                                class: "text-input",
                                value: note,
                                placeholder: "Ej. luz / fiado",
                                maxlength: "200",
                                oninput: move |event| { state.write().payment_note = event.value(); },
                            }

                            // 8. Evidencia
                            label { class: "field-label", "Evidencia (opcional)" }
                            label { class: "file-drop",
                                span { class: "file-drop-icon", Icon { name: "camera", class: "icon" } }
                                span { class: "file-drop-copy",
                                    strong { "Adjuntar imagen" }
                                    small { class: "muted", "Toca para elegir una foto" }
                                }
                                input {
                                    id: "evidence-file-payment",
                                    class: "file-input-native",
                                    r#type: "file",
                                    accept: "image/*",
                                }
                            }
                            if let Some(name) = &evidence_name {
                                div { class: "evidence-row",
                                    span { class: "grow muted",
                                        Icon { name: "paperclip", class: "inline-icon" }
                                        "{name}"
                                    }
                                    button { class: "link small-link", onclick: move |_| state.write().clear_evidence(),
                                        "Quitar"
                                    }
                                }
                            }

                            // 9. Botón guardar
                            if let Some(message) = &feedback {
                                p { class: "feedback", "{message}" }
                            }
                            button { class: "primary wide", onclick: move |_| state.write().add_payment(),
                                "Guardar pago"
                            }
                            button { class: "secondary wide", onclick: move |_| state.write().close_payment_modal(),
                                "Cancelar"
                            }
                        }
                    }
                }
            }
        }
    }
}
