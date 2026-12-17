use chrono::Datelike;
use dioxus::prelude::*;
use finance_core::{
    CategoryId, MovementMethod, PaymentMethod, PaymentStatus, RecurringPayment, RecurringPaymentId,
    format_cents_input,
};

use crate::{
    components::icon::{Icon, icon_for_category},
    state::{AppState, EntryCurrency, PaymentKind, display_ves, format_date, money_usd, money_ves},
    views::payment_entry::PaymentEntry,
};

#[derive(Props, Clone, PartialEq)]
pub struct PaymentsProps {
    pub state: Signal<AppState>,
}

#[derive(Props, Clone, PartialEq)]
struct CategoryChipProps {
    id: CategoryId,
    icon: &'static str,
    label: String,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn CategoryChip(props: CategoryChipProps) -> Element {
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

#[derive(Props, Clone, PartialEq)]
struct MethodChipProps {
    method: PaymentMethod,
    icon: &'static str,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn MethodChip(props: MethodChipProps) -> Element {
    let mut state = props.state;
    let method = props.method;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().payment_method = method; },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{method.label()}" }
        }
    }
}

struct PaymentRowView {
    name: String,
    schedule: String,
    detail: String,
    amount_usd: String,
    secondary: Option<String>,
    is_paid: bool,
    id: RecurringPaymentId,
}

impl Clone for PaymentRowView {
    fn clone(&self) -> Self {
        PaymentRowView {
            name: self.name.clone(),
            schedule: self.schedule.clone(),
            detail: self.detail.clone(),
            amount_usd: self.amount_usd.clone(),
            secondary: self.secondary.clone(),
            is_paid: self.is_paid,
            id: self.id,
        }
    }
}

#[component]
pub fn Payments(props: PaymentsProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let rate = snapshot.exchange_rate_cents;
    let today = chrono::Local::now().date_naive();
    let rows: Vec<RecurringPayment> = snapshot
        .payments
        .iter()
        .filter(|payment| {
            let status = payment.status(today);
            let is_done = status == PaymentStatus::Paid
                || (!payment.is_one_time()
                    && !payment.no_due_date
                    && payment.last_paid_period == Some((today.year(), today.month())));
            !(is_done && (payment.is_one_time() || payment.no_due_date))
        })
        .cloned()
        .collect();
    drop(snapshot);

    // ── Precalcular filas de pago para el historial ──
    let payment_rows: Vec<PaymentRowView> = rows
        .iter()
        .map(|payment| {
            let status = payment.status(today);
            let is_paid = status == PaymentStatus::Paid
                || (!payment.is_one_time()
                    && !payment.no_due_date
                    && payment.last_paid_period == Some((today.year(), today.month())));
            let schedule = if payment.no_due_date {
                "sin fecha de vencimiento".to_owned()
            } else {
                match payment.due_date {
                    Some(date) => format!("fecha {}", format_date(date)),
                    None if payment.due_day_last => "último día del mes".to_owned(),
                    None => format!("día {}", payment.due_day),
                }
            };
            let mut detail = vec![payment.method.label().to_owned(), schedule.clone()];
            if payment.method == PaymentMethod::CreditCard
                && let (Some(close), Some(due)) =
                    (payment.statement_closing_day, payment.payment_due_day)
            {
                detail.push(format!("corte día {close}"));
                detail.push(format!("límite día {due}"));
            }
            if let Some(note) = payment.note.as_deref()
                && !note.trim().is_empty()
            {
                detail.push(note.trim().to_owned());
            }
            let remaining = payment.remaining_cents();
            let display_cents = if is_paid {
                payment.amount.cents()
            } else {
                remaining
            };
            let show_original = display_cents == payment.amount.cents();
            let secondary = display_ves(
                display_cents,
                rate,
                if show_original {
                    payment.original_amount_cents
                } else {
                    None
                },
                if show_original {
                    payment.original_currency.as_deref()
                } else {
                    None
                },
            )
            .or_else(|| money_ves(display_cents, rate));

            PaymentRowView {
                name: payment.name.clone(),
                schedule,
                detail: detail.join(" . "),
                amount_usd: money_usd(display_cents),
                secondary,
                is_paid,
                id: payment.id,
            }
        })
        .collect();

    // ── Señales locales para controlar qué formulario mostrar ──
    let mut show_new_payment = use_signal(|| false);
    let mut show_pending_income = use_signal(|| false);

    // ── Valores del estado para el formulario de nuevo pago ──
    let (
        payment_name,
        payment_amount,
        payment_date,
        payment_note,
        payment_method,
        entry_currency,
        payment_category_id,
        payment_kind,
        payment_no_due,
        payment_due_day_last,
        payment_start_next_month,
        cashea_initial,
        cashea_installments,
        cashea_installment,
        cashea_purchase_date,
        credit_closing_day,
        credit_due_day,
        feedback,
        categories,
        pending_income_name,
        pending_income_amount,
        pending_income_currency,
        pending_income_method,
        pending_income_note,
        pending_incomes,
    ) = {
        let s = state.read();
        (
            s.payment_name.clone(),
            s.payment_amount.clone(),
            s.payment_date.clone(),
            s.payment_note.clone(),
            s.payment_method,
            s.entry_currency,
            s.payment_category_id,
            s.payment_kind,
            s.payment_no_due,
            s.payment_due_day_last,
            s.payment_start_next_month,
            s.cashea_initial.clone(),
            s.cashea_installments.clone(),
            s.cashea_installment.clone(),
            s.cashea_purchase_date.clone(),
            s.credit_closing_day.clone(),
            s.credit_due_day.clone(),
            s.feedback.clone(),
            s.categories.clone(),
            s.pending_income_name.clone(),
            s.pending_income_amount.clone(),
            s.pending_income_currency,
            s.pending_income_method,
            s.pending_income_note.clone(),
            s.pending_incomes.clone(),
        )
    };

    let amount_display = format_cents_input(&payment_amount, entry_currency.code());
    let cashea_total =
        cashea_initial.parse::<i64>().unwrap_or(0) + cashea_installment.parse::<i64>().unwrap_or(0);

    let chips: Vec<CategoryChipProps> = categories
        .iter()
        .map(|category| CategoryChipProps {
            id: category.id,
            icon: icon_for_category(&category.name, category.icon.as_deref()),
            label: category.name.clone(),
            active: payment_category_id == Some(category.id),
            state,
        })
        .collect();

    let methods = [
        PaymentMethod::Cash,
        PaymentMethod::Transfer,
        PaymentMethod::Cashea,
        PaymentMethod::CreditCard,
        PaymentMethod::Other,
    ];

    let amount_label = if payment_method == PaymentMethod::CreditCard {
        "Monto a pagar (opcional)"
    } else {
        "Importe"
    };

    rsx! {
        div { class: "page",
            // ── Botones principales (sin iconos) ──
            div { class: "row-buttons",
                button {
                    class: "primary",
                    onclick: move |_| {
                        show_new_payment.set(true);
                        show_pending_income.set(false);
                    },
                    "Registra nuevo pago"
                }
                button {
                    class: "secondary",
                    onclick: move |_| {
                        show_pending_income.set(true);
                        show_new_payment.set(false);
                    },
                    "Registrar por recibir"
                }
            }

            // ── Historial de pagos por día ──
            PaymentEntry { state }

            // ── Modal: Nuevo pago ──
            if show_new_payment() {
                div { class: "overlay", role: "dialog", aria_label: "Registrar pago",
                    div { class: "modal",
                        h3 { "Nuevo pago" }

                        div { class: "modal-body",
                            label { class: "field-label", "Nombre" }
                            input {
                                class: "text-input",
                                value: "{payment_name}",
                                placeholder: "Ej. Luz / Fiado tienda",
                                maxlength: "40",
                                oninput: move |event| { state.write().payment_name = event.value(); },
                            }

                            label { class: "field-label", "Método" }
                            div { class: "category-grid two",
                                for method in methods {
                                    MethodChip {
                                        method,
                                        icon: match method {
                                            PaymentMethod::Cashea => "cashea",
                                            PaymentMethod::Transfer => "transfer",
                                            PaymentMethod::Cash => "cash",
                                            PaymentMethod::CreditCard => "card",
                                            PaymentMethod::Other => "other",
                                        },
                                        active: payment_method == method,
                                        state,
                                    }
                                }
                            }

                            if payment_method != PaymentMethod::Cashea {
                                label { class: "field-label", "{amount_label}" }
                                input {
                                    class: "amount-input",
                                    value: "{amount_display}",
                                    inputmode: "numeric",
                                    placeholder: "0.00",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().payment_amount = digits;
                                    },
                                }
                            }

                            label { class: "field-label", "Moneda" }
                            div { class: "category-grid two",
                                button {
                                    class: if entry_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().set_entry_currency(EntryCurrency::Usd),
                                    "USD"
                                }
                                button {
                                    class: if entry_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().set_entry_currency(EntryCurrency::Ves),
                                    "Bs"
                                }
                            }

                            if payment_method == PaymentMethod::Cashea {
                                p { class: "muted", "Cashea: inicial + cuotas cada 14 días (sin interés)." }
                                label { class: "field-label", "Fecha de compra" }
                                input {
                                    class: "text-input",
                                    r#type: "date",
                                    value: "{cashea_purchase_date}",
                                    oninput: move |event| { state.write().cashea_purchase_date = event.value(); },
                                }
                                label { class: "field-label", "Pago inicial" }
                                input {
                                    class: "amount-input",
                                    value: "{format_cents_input(&cashea_initial, entry_currency.code())}",
                                    inputmode: "numeric",
                                    placeholder: "0.00 (puede ser 0)",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        let mut s = state.write();
                                        s.cashea_initial = digits;
                                        s.sync_cashea_total();
                                    },
                                }
                                label { class: "field-label", "Cantidad de cuotas" }
                                input {
                                    class: "text-input",
                                    value: "{cashea_installments}",
                                    inputmode: "numeric",
                                    placeholder: "3",
                                    maxlength: "2",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        let mut s = state.write();
                                        s.cashea_installments = digits;
                                        s.sync_cashea_total();
                                    },
                                }
                                label { class: "field-label", "Monto de cada cuota" }
                                input {
                                    class: "amount-input",
                                    value: "{format_cents_input(&cashea_installment, entry_currency.code())}",
                                    inputmode: "numeric",
                                    placeholder: "0.00",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        let mut s = state.write();
                                        s.cashea_installment = digits;
                                        s.sync_cashea_total();
                                    },
                                }
                                p { class: "muted", "Total: {format_cents_input(&cashea_total.to_string(), entry_currency.code())}" }
                            } else if payment_method == PaymentMethod::CreditCard {
                                p { class: "muted", "Tarjeta de crédito: registra corte y día límite. El monto puede quedar en 0 y actualizarse después." }
                                label { class: "field-label", "Día de corte" }
                                input {
                                    class: "text-input",
                                    value: "{credit_closing_day}",
                                    inputmode: "numeric",
                                    placeholder: "20",
                                    maxlength: "2",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().credit_closing_day = digits;
                                    },
                                }
                                label { class: "field-label", "Día límite de pago" }
                                input {
                                    class: "text-input",
                                    value: "{credit_due_day}",
                                    inputmode: "numeric",
                                    placeholder: "15",
                                    maxlength: "2",
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().credit_due_day = digits;
                                    },
                                }
                            } else {
                                label { class: "field-label", "Vencimiento" }
                                div { class: "category-grid three",
                                    button {
                                        class: if !payment_no_due && payment_kind == PaymentKind::Monthly { "chip active" } else { "chip" },
                                        onclick: move |_| {
                                            let mut s = state.write();
                                            s.payment_no_due = false;
                                            s.payment_kind = PaymentKind::Monthly;
                                        },
                                        "Mensual"
                                    }
                                    button {
                                        class: if !payment_no_due && payment_kind == PaymentKind::OneTime { "chip active" } else { "chip" },
                                        onclick: move |_| {
                                            let mut s = state.write();
                                            s.payment_no_due = false;
                                            s.payment_kind = PaymentKind::OneTime;
                                        },
                                        "Fecha única"
                                    }
                                    button {
                                        class: if payment_no_due { "chip active" } else { "chip" },
                                        onclick: move |_| {
                                            let mut s = state.write();
                                            s.payment_no_due = true;
                                        },
                                        "Sin fecha"
                                    }
                                }

                                if payment_no_due {
                                    p { class: "muted", "Sin fecha de vencimiento. Queda pendiente hasta que la marques como pagada (ej. fiado/deuda)." }
                                } else if payment_kind == PaymentKind::Monthly {
                                    if !payment_due_day_last {
                                        label { class: "field-label", "Día del mes" }
                                        input {
                                            class: "text-input",
                                            value: "{payment_date}",
                                            inputmode: "numeric",
                                            placeholder: "25",
                                            maxlength: "2",
                                            oninput: move |event| { state.write().payment_day = event.value(); },
                                        }
                                    }
                                    div { class: "row-buttons",
                                        button {
                                            class: if payment_due_day_last { "chip active" } else { "chip" },
                                            onclick: move |_| {
                                                let mut s = state.write();
                                                s.payment_due_day_last = !s.payment_due_day_last;
                                            },
                                            "Último día del mes"
                                        }
                                        button {
                                            class: if payment_start_next_month { "chip active" } else { "chip" },
                                            onclick: move |_| {
                                                let mut s = state.write();
                                                s.payment_start_next_month = !s.payment_start_next_month;
                                            },
                                            "Empieza el mes que viene"
                                        }
                                    }
                                } else {
                                    label { class: "field-label", "Fecha" }
                                    input {
                                        class: "text-input",
                                        r#type: "date",
                                        value: "{payment_date}",
                                        oninput: move |event| { state.write().payment_date = event.value(); },
                                    }
                                    p { class: "date-hint", "Formato: dd/mm/aaaa." }
                                }
                            }

                            label { class: "field-label", "Categoría" }
                            div { class: "category-grid",
                                for chip in chips {
                                    CategoryChip { ..chip }
                                }
                            }

                            label { class: "field-label", "Nota (opcional)" }
                            input {
                                class: "text-input",
                                value: "{payment_note}",
                                placeholder: "Ej. fiado tienda / cuota 3/6",
                                maxlength: "200",
                                oninput: move |event| { state.write().payment_note = event.value(); },
                            }

                            if let Some(message) = &feedback {
                                p { class: "feedback", "{message}" }
                            }
                            button { class: "primary wide", onclick: move |_| state.write().add_payment(),
                                "Crear pago"
                            }
                            button { class: "secondary wide", onclick: move |_| show_new_payment.set(false),
                                "Cancelar"
                            }
                        }
                    }
                }
            }

            // ── Modal: Por recibir ──
            if show_pending_income() {
                div { class: "overlay", role: "dialog", aria_label: "Registrar cobro",
                    div { class: "modal",
                        h3 { "Por recibir" }

                        div { class: "modal-body",
                            label { class: "field-label", "Nombre del cobro" }
                            input {
                                class: "text-input",
                                value: "{pending_income_name}",
                                placeholder: "Ej. Juan . fiado",
                                maxlength: "60",
                                oninput: move |event| { state.write().pending_income_name = event.value(); },
                            }

                            label { class: "field-label", "Monto" }
                            input {
                                class: "amount-input",
                                value: "{format_cents_input(&pending_income_amount, pending_income_currency.code())}",
                                inputmode: "numeric",
                                placeholder: "0.00",
                                oninput: move |event| {
                                    let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                    state.write().pending_income_amount = digits;
                                },
                            }

                            label { class: "field-label", "Moneda" }
                            div { class: "category-grid two",
                                button {
                                    class: if pending_income_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().pending_income_currency = EntryCurrency::Usd,
                                    "USD"
                                }
                                button {
                                    class: if pending_income_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().pending_income_currency = EntryCurrency::Ves,
                                    "Bs"
                                }
                            }

                            label { class: "field-label", "Cómo te van a pagar" }
                            div { class: "category-grid two",
                                button {
                                    class: if pending_income_method == MovementMethod::Cash { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().pending_income_method = MovementMethod::Cash,
                                    Icon { name: "cash", class: "chip-icon" }
                                    span { "Efectivo" }
                                }
                                button {
                                    class: if pending_income_method == MovementMethod::BankTransfer { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().pending_income_method = MovementMethod::BankTransfer,
                                    Icon { name: "transfer", class: "chip-icon" }
                                    span { "Transferencia" }
                                }
                                button {
                                    class: if pending_income_method == MovementMethod::Other { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().pending_income_method = MovementMethod::Other,
                                    Icon { name: "other", class: "chip-icon" }
                                    span { "Otro" }
                                }
                            }

                            label { class: "field-label", "Nota (opcional)" }
                            input {
                                class: "text-input",
                                value: "{pending_income_note}",
                                placeholder: "Ej. pago semanal",
                                maxlength: "200",
                                oninput: move |event| { state.write().pending_income_note = event.value(); },
                            }

                            button {
                                class: "primary wide",
                                onclick: move |_| state.write().add_pending_income(),
                                "+ Agregar cobro pendiente"
                            }
                            button { class: "secondary wide", onclick: move |_| show_pending_income.set(false),
                                "Cancelar"
                            }

                            // Lista de cobros pendientes
                            if !pending_incomes.is_empty() {
                                div { class: "card",
                                    h3 { "Cobros pendientes" }
                                    for item in pending_incomes.iter().cloned() {
                                        div { class: "expense-row",
                                            div { class: "expense-icon",
                                                Icon { name: "income", class: "row-icon" }
                                            }
                                            div { class: "expense-info",
                                                strong { "{item.name}" }
                                                small { class: "muted", "{item.currency.code()} . {item.method.label()}" }
                                                if !item.note.is_empty() {
                                                    small { class: "muted", "{item.note}" }
                                                }
                                            }
                                            div { class: "expense-amounts",
                                                span { class: "expense-amount", "{crate::state::money_in(item.amount_cents, item.currency.code())}" }
                                            }
                                            div { class: "expense-actions",
                                                button {
                                                    class: "chip small",
                                                    onclick: move |_| state.write().request_receive_income(item.id),
                                                    "Recibir"
                                                }
                                                button {
                                                    class: "icon-button",
                                                    aria_label: "Eliminar cobro pendiente",
                                                    onclick: move |_| state.write().remove_pending_income(item.id),
                                                    Icon { name: "close", class: "icon" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── Lista de pagos existentes (solo cuando no hay modal abierto) ──
            if !show_new_payment() && !show_pending_income() {
                if !payment_rows.is_empty() {
                    div { class: "card",
                        h3 { "Pagos por hacer" }
                        p { class: "muted",
                            "Los mensuales se programan de nuevo al pagarlos; los de fecha única quedan marcados como pagados."
                        }
                        for row in payment_rows.iter().cloned() {
                            div { class: "payment-row",
                                div { class: "grow",
                                    strong { "{row.name}" }
                                    small { class: "muted", "{row.schedule}" }
                                    small { class: "muted", "{row.detail}" }
                                }
                                span { class: "expense-amount", "{row.amount_usd}" }
                                if let Some(secondary) = &row.secondary {
                                    small { class: "muted", "({secondary})" }
                                }
                                if !row.is_paid {
                                    button {
                                        class: "primary small",
                                        onclick: move |_| state.write().request_payment(row.id),
                                        "Pagar"
                                    }
                                }
                                button {
                                    class: "icon-button",
                                    aria_label: "Eliminar pago",
                                    onclick: move |_| state.write().request_remove_payment(row.id),
                                    Icon { name: "close", class: "icon" }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "card",
                        p { class: "muted", "Aún no tienes pagos registrados." }
                    }
                }
            }
        }
    }
}
