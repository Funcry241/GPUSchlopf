// Accessors for this tray build only. Inspect active orders, never scan history.
impl Ledger {
    pub(crate) fn tray_busy(&self) -> bool {
        !self.items.is_empty() || !self.plaetze.is_empty() || !self.orders.active.is_empty()
    }
    pub(crate) fn tray_state(&self, cards: &[Card]) -> u64 {
        let mut state = self.status((1, 0), cards)[1];
        if state == 4 {
            return 4;
        }
        if self.tray_busy() {
            state = 3;
        }
        for key in self.orders.active.values() {
            match self.status(*key, cards)[1] {
                4 => return 4,
                2 => state = 2,
                _ => {}
            }
        }
        state
    }
}
