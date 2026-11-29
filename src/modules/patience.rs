use super::{DataBus, MiniModule};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Card {
    suit: u8, // 0=Spades, 1=Hearts, 2=Clubs, 3=Diamonds
    rank: u8, // 1=A .. 13=K
    face_up: bool,
}

impl Card {
    fn is_red(self) -> bool {
        self.suit == 1 || self.suit == 3
    }

    fn label(self) -> String {
        let r = match self.rank {
            1 => "A",
            11 => "J",
            12 => "Q",
            13 => "K",
            2 => "2",
            3 => "3",
            4 => "4",
            5 => "5",
            6 => "6",
            7 => "7",
            8 => "8",
            9 => "9",
            _ => "10",
        };
        let s = match self.suit {
            0 => "S",
            1 => "H",
            2 => "C",
            _ => "D",
        };
        format!("{}{}", r, s)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Waste,
    Tableau { col: usize, idx: usize },
}

pub struct PatienceModule {
    stock: Vec<Card>,
    waste: Vec<Card>,
    foundations: [Vec<Card>; 4],
    tableau: [Vec<Card>; 7],
    selected: Option<Selection>,
    score: i32,
    moves: u32,
    seed: u64,
    status: String,
    initialized: bool,
}

impl Default for PatienceModule {
    fn default() -> Self {
        let mut m = Self {
            stock: Vec::new(),
            waste: Vec::new(),
            foundations: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            tableau: [
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ],
            selected: None,
            score: 0,
            moves: 0,
            seed: 0x5EED_CAFE_1234_5678,
            status: "Click Stock to draw, or click a card then its destination.".to_owned(),
            initialized: false,
        };
        m.deal_new_game();
        m
    }
}

impl PatienceModule {
    const CARD_W: f32 = 64.0;
    const CARD_H: f32 = 88.0;
    const COL_GAP: f32 = 12.0;
    const PAD_X: f32 = 18.0;
    const TOP_Y: f32 = 16.0;
    const TAB_Y: f32 = 124.0;
    const FAN_DY: f32 = 22.0;

    fn next_rand(&mut self) -> u64 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.seed >> 16
    }

    fn deal_new_game(&mut self) {
        let mut deck = Vec::with_capacity(52);
        for suit in 0..4u8 {
            for rank in 1..=13u8 {
                deck.push(Card {
                    suit,
                    rank,
                    face_up: false,
                });
            }
        }
        // Deterministic Fisher-Yates shuffle
        for i in (1..deck.len()).rev() {
            let j = (self.next_rand() as usize) % (i + 1);
            deck.swap(i, j);
        }

        self.stock.clear();
        self.waste.clear();
        for f in &mut self.foundations {
            f.clear();
        }
        for t in &mut self.tableau {
            t.clear();
        }

        for col in 0..7 {
            for row in 0..=col {
                if let Some(mut c) = deck.pop() {
                    c.face_up = row == col;
                    self.tableau[col].push(c);
                }
            }
        }
        self.stock = deck;
        self.selected = None;
        self.score = 0;
        self.moves = 0;
        self.status = "New deal! Click Stock to draw or move cards to build foundations.".to_owned();
    }

    fn can_place_on_foundation(&self, card: Card, f_idx: usize) -> bool {
        match self.foundations[f_idx].last() {
            None => card.rank == 1,
            Some(top) => top.suit == card.suit && card.rank == top.rank + 1,
        }
    }

    fn can_place_on_tableau(&self, card: Card, col: usize) -> bool {
        match self.tableau[col].last() {
            None => card.rank == 13,
            Some(top) => top.face_up && top.is_red() != card.is_red() && card.rank + 1 == top.rank,
        }
    }

    fn flip_exposed_top(&mut self, col: usize) {
        if let Some(top) = self.tableau[col].last_mut() {
            if !top.face_up {
                top.face_up = true;
                self.score += 5;
            }
        }
    }

    fn try_auto_foundation(&mut self) -> bool {
        if let Some(&card) = self.waste.last() {
            for f in 0..4 {
                if self.can_place_on_foundation(card, f) {
                    self.waste.pop();
                    self.foundations[f].push(card);
                    self.score += 10;
                    self.moves += 1;
                    self.status = format!("Moved {} to Foundation.", card.label());
                    return true;
                }
            }
        }
        for col in 0..7 {
            if let Some(&card) = self.tableau[col].last() {
                if card.face_up {
                    for f in 0..4 {
                        if self.can_place_on_foundation(card, f) {
                            self.tableau[col].pop();
                            self.foundations[f].push(card);
                            self.flip_exposed_top(col);
                            self.score += 10;
                            self.moves += 1;
                            self.status = format!("Moved {} to Foundation.", card.label());
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn handle_click(&mut self, mx: f32, my: f32) {
        let col_x = |c: usize| Self::PAD_X + c as f32 * (Self::CARD_W + Self::COL_GAP);

        // 1. Top row: Stock (col 0), Waste (col 1), Foundations (cols 3..=6)
        if my >= Self::TOP_Y && my <= Self::TOP_Y + Self::CARD_H {
            // Stock click
            if mx >= col_x(0) && mx <= col_x(0) + Self::CARD_W {
                self.selected = None;
                if let Some(mut c) = self.stock.pop() {
                    c.face_up = true;
                    self.waste.push(c);
                    self.moves += 1;
                    self.status = format!("Drew {}.", c.label());
                } else if !self.waste.is_empty() {
                    while let Some(mut c) = self.waste.pop() {
                        c.face_up = false;
                        self.stock.push(c);
                    }
                    self.status = "Recycled waste pile back to stock.".to_owned();
                }
                return;
            }
            // Waste click
            if mx >= col_x(1) && mx <= col_x(1) + Self::CARD_W {
                if !self.waste.is_empty() {
                    if self.selected == Some(Selection::Waste) {
                        self.selected = None;
                    } else {
                        self.selected = Some(Selection::Waste);
                        if let Some(c) = self.waste.last() {
                            self.status = format!("Selected {} from Waste.", c.label());
                        }
                    }
                }
                return;
            }
            // Foundations (cols 3..7)
            for f in 0..4 {
                let fx = col_x(f + 3);
                if mx >= fx && mx <= fx + Self::CARD_W {
                    if let Some(sel) = self.selected {
                        match sel {
                            Selection::Waste => {
                                if let Some(&card) = self.waste.last() {
                                    if self.can_place_on_foundation(card, f) {
                                        self.waste.pop();
                                        self.foundations[f].push(card);
                                        self.score += 10;
                                        self.moves += 1;
                                        self.selected = None;
                                        self.status = format!("Placed {} on Foundation!", card.label());
                                    }
                                }
                            }
                            Selection::Tableau { col, idx } => {
                                if idx + 1 == self.tableau[col].len() {
                                    let card = self.tableau[col][idx];
                                    if self.can_place_on_foundation(card, f) {
                                        self.tableau[col].pop();
                                        self.foundations[f].push(card);
                                        self.flip_exposed_top(col);
                                        self.score += 10;
                                        self.moves += 1;
                                        self.selected = None;
                                        self.status = format!("Placed {} on Foundation!", card.label());
                                    }
                                }
                            }
                        }
                    }
                    return;
                }
            }
        }

        // 2. Tableau columns (cols 0..7)
        if my >= Self::TAB_Y {
            for col in 0..7 {
                let tx = col_x(col);
                if mx >= tx && mx <= tx + Self::CARD_W {
                    // Try moving currently selected card(s) onto this column
                    if let Some(sel) = self.selected {
                        match sel {
                            Selection::Waste => {
                                if let Some(&card) = self.waste.last() {
                                    if self.can_place_on_tableau(card, col) {
                                        self.waste.pop();
                                        self.tableau[col].push(card);
                                        self.score += 5;
                                        self.moves += 1;
                                        self.selected = None;
                                        self.status = format!("Moved {} to column {}.", card.label(), col + 1);
                                        return;
                                    }
                                }
                            }
                            Selection::Tableau { col: src, idx } if src != col => {
                                let lead = self.tableau[src][idx];
                                if self.can_place_on_tableau(lead, col) {
                                    let stack: Vec<Card> = self.tableau[src].drain(idx..).collect();
                                    self.tableau[col].extend(stack);
                                    self.flip_exposed_top(src);
                                    self.score += 5;
                                    self.moves += 1;
                                    self.selected = None;
                                    self.status = format!("Moved {} to column {}.", lead.label(), col + 1);
                                    return;
                                }
                            }
                            _ => {}
                        }
                    }

                    // Otherwise select a face-up card in this column
                    let len = self.tableau[col].len();
                    if len == 0 {
                        self.selected = None;
                        return;
                    }
                    let mut picked = None;
                    for idx in (0..len).rev() {
                        let cy = Self::TAB_Y + idx as f32 * Self::FAN_DY;
                        let ch = if idx + 1 == len { Self::CARD_H } else { Self::FAN_DY };
                        if my >= cy && my <= cy + ch && self.tableau[col][idx].face_up {
                            picked = Some(idx);
                            break;
                        }
                    }
                    if let Some(idx) = picked {
                        self.selected = Some(Selection::Tableau { col, idx });
                        self.status = format!(
                            "Selected {} (col {}). Click destination.",
                            self.tableau[col][idx].label(),
                            col + 1
                        );
                    } else {
                        self.selected = None;
                    }
                    return;
                }
            }
        }
        self.selected = None;
    }

    fn draw_card(out: &mut String, x: f32, y: f32, card: Card, selected: bool) {
        let w = Self::CARD_W;
        let h = Self::CARD_H;
        if selected {
            out.push_str(&format!("rect {} {} {} {} 250 204 21\n", x - 2.0, y - 2.0, w + 4.0, h + 4.0));
        } else {
            out.push_str(&format!("rect {} {} {} {} 20 55 34\n", x - 1.0, y - 1.0, w + 2.0, h + 2.0));
        }
        if card.face_up {
            out.push_str(&format!("rect {} {} {} {} 252 252 250\n", x, y, w, h));
            let (r, g, b) = if card.is_red() { (205, 32, 38) } else { (24, 28, 36) };
            out.push_str(&format!("ctext {} {} {} {} {} {}\n", x + 6.0, y + 6.0, r, g, b, card.label()));
            out.push_str(&format!("ctext {} {} {} {} {} {}\n", x + 22.0, y + 36.0, r, g, b, card.label()));
        } else {
            out.push_str(&format!("rect {} {} {} {} 36 82 158\n", x, y, w, h));
            out.push_str(&format!("rect {} {} {} {} 58 110 194\n", x + 5.0, y + 5.0, w - 10.0, h - 10.0));
        }
    }

    fn render_commands(&self) -> String {
        let mut out = String::new();
        let col_x = |c: usize| Self::PAD_X + c as f32 * (Self::CARD_W + Self::COL_GAP);

        // Classic green felt table
        out.push_str("rect 0 0 560 440 24 108 58\n");

        // Stock pile
        if let Some(&top) = self.stock.last() {
            Self::draw_card(&mut out, col_x(0), Self::TOP_Y, top, false);
            out.push_str(&format!("text {} {} {}\n", col_x(0) + 22.0, Self::TOP_Y + 36.0, self.stock.len()));
        } else {
            out.push_str(&format!("rect {} {} {} {} 18 82 44\n", col_x(0), Self::TOP_Y, Self::CARD_W, Self::CARD_H));
            out.push_str(&format!("text {} {} O\n", col_x(0) + 26.0, Self::TOP_Y + 34.0));
        }

        // Waste pile
        if let Some(&top) = self.waste.last() {
            Self::draw_card(&mut out, col_x(1), Self::TOP_Y, top, self.selected == Some(Selection::Waste));
        } else {
            out.push_str(&format!("rect {} {} {} {} 18 82 44\n", col_x(1), Self::TOP_Y, Self::CARD_W, Self::CARD_H));
        }

        // 4 Foundations
        for f in 0..4 {
            let fx = col_x(f + 3);
            if let Some(&top) = self.foundations[f].last() {
                Self::draw_card(&mut out, fx, Self::TOP_Y, top, false);
            } else {
                out.push_str(&format!("rect {} {} {} {} 18 82 44\n", fx, Self::TOP_Y, Self::CARD_W, Self::CARD_H));
                out.push_str(&format!("text {} {} A\n", fx + 26.0, Self::TOP_Y + 34.0));
            }
        }

        // 7 Tableau columns
        for col in 0..7 {
            let tx = col_x(col);
            if self.tableau[col].is_empty() {
                out.push_str(&format!("rect {} {} {} {} 18 82 44\n", tx, Self::TAB_Y, Self::CARD_W, Self::CARD_H));
                out.push_str(&format!("text {} {} K\n", tx + 26.0, Self::TAB_Y + 34.0));
            } else {
                for (idx, &card) in self.tableau[col].iter().enumerate() {
                    let cy = Self::TAB_Y + idx as f32 * Self::FAN_DY;
                    let is_sel = match self.selected {
                        Some(Selection::Tableau { col: sc, idx: si }) => sc == col && idx >= si,
                        _ => false,
                    };
                    Self::draw_card(&mut out, tx, cy, card, is_sel);
                }
            }
        }

        out
    }

    fn sync_bus(&self, bus: &mut DataBus) {
        let won = self.foundations.iter().all(|f| f.len() == 13);
        let status = if won {
            format!("YOU WIN! Final Score: {} in {} moves!", self.score, self.moves)
        } else {
            self.status.clone()
        };
        bus.strings.insert("patience.commands".to_owned(), self.render_commands());
        bus.strings.insert("patience.status".to_owned(), status);
        bus.strings.insert("patience.score".to_owned(), format!("Score: {}  |  Moves: {}", self.score, self.moves));
    }
}

impl MiniModule for PatienceModule {
    fn name(&self) -> &'static str {
        "Patience Solitaire Engine"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if !self.initialized {
            self.initialized = true;
            self.sync_bus(bus);
        }

        let mut changed = false;

        if bus.triggered("patience.clicked") {
            let mx = bus.floats.get("canvas.mouse_x").copied().unwrap_or(-1.0);
            let my = bus.floats.get("canvas.mouse_y").copied().unwrap_or(-1.0);
            self.handle_click(mx, my);
            changed = true;
        }
        if bus.triggered("patience.auto") {
            if !self.try_auto_foundation() {
                self.status = "No cards ready for Foundation right now.".to_owned();
            }
            changed = true;
        }
        if bus.triggered("patience.new_deal") {
            self.deal_new_game();
            changed = true;
        }

        if changed {
            self.sync_bus(bus);
        }
    }
}
