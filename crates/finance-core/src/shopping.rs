use crate::money::Currency;

/// Ítem de lista de compras: algo que el usuario necesita comprar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShoppingItem {
    pub id: u64,
    pub name: String,
    pub quantity: String,
    pub price_cents: Option<i64>,
    pub iva_cents: Option<i64>,
    pub bought: bool,
    pub bought_date: Option<String>,
    pub currency: Currency,
}

impl ShoppingItem {
    /// Total del ítem (precio + IVA) en centavos.
    pub fn total_cents(&self) -> i64 {
        self.price_cents.unwrap_or(0) + self.iva_cents.unwrap_or(0)
    }

    /// Indica si el ítem está listo para registrar (comprado y con precio).
    pub fn is_ready(&self) -> bool {
        self.bought && self.price_cents.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Currency;

    fn item() -> ShoppingItem {
        ShoppingItem {
            id: ShoppingItemId::new(1),
            name: "Leche".into(),
            quantity: "2".into(),
            price_cents: Some(1000),
            iva_cents: Some(160),
            bought: true,
            bought_date: Some("2026-12-17".to_owned()),
            currency: Currency::new("VES").unwrap(),
        }
    }

    #[test]
    fn shopping_item_total_includes_iva() {
        let item = item();
        assert_eq!(item.total_cents(), 1160);
    }

    #[test]
    fn shopping_item_ready_when_bought_with_price() {
        let mut item = item();
        assert!(item.is_ready());

        item.bought = false;
        assert!(!item.is_ready());

        item.bought = true;
        item.price_cents = None;
        assert!(!item.is_ready());
    }

    #[test]
    fn shopping_item_not_ready_without_price() {
        let mut item = item();
        item.price_cents = None;
        assert!(!item.is_ready());
    }
}
