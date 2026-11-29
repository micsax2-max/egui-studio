use super::{DataBus, MiniModule};

const PUZZLES: [([u8; 81], [u8; 81]); 3] = [
    (
        [
            5, 3, 0, 0, 7, 0, 0, 0, 0,
            6, 0, 0, 1, 9, 5, 0, 0, 0,
            0, 9, 8, 0, 0, 0, 0, 6, 0,
            8, 0, 0, 0, 6, 0, 0, 0, 3,
            4, 0, 0, 8, 0, 3, 0, 0, 1,
            7, 0, 0, 0, 2, 0, 0, 0, 6,
            0, 6, 0, 0, 0, 0, 2, 8, 0,
            0, 0, 0, 4, 1, 9, 0, 0, 5,
            0, 0, 0, 0, 8, 0, 0, 7, 9,
        ],
        [
            5, 3, 4, 6, 7, 8, 9, 1, 2,
            6, 7, 2, 1, 9, 5, 3, 4, 8,
            1, 9, 8, 3, 4, 2, 5, 6, 7,
            8, 5, 9, 7, 6, 1, 4, 2, 3,
            4, 2, 6, 8, 5, 3, 7, 9, 1,
            7, 1, 3, 9, 2, 4, 8, 5, 6,
            9, 6, 1, 5, 3, 7, 2, 8, 4,
            2, 8, 7, 4, 1, 9, 6, 3, 5,
            3, 4, 5, 2, 8, 6, 1, 7, 9,
        ],
    ),
    (
        [
            0, 0, 0, 2, 6, 0, 7, 0, 1,
            6, 8, 0, 0, 7, 0, 0, 9, 0,
            1, 9, 0, 0, 0, 4, 5, 0, 0,
            8, 2, 0, 1, 0, 0, 0, 4, 0,
            0, 0, 4, 6, 0, 2, 9, 0, 0,
            0, 5, 0, 0, 0, 3, 0, 2, 8,
            0, 0, 9, 3, 0, 0, 0, 7, 4,
            0, 4, 0, 0, 5, 0, 0, 3, 6,
            7, 0, 3, 0, 1, 8, 0, 0, 0,
        ],
        [
            4, 3, 5, 2, 6, 9, 7, 8, 1,
            6, 8, 2, 5, 7, 1, 4, 9, 3,
            1, 9, 7, 8, 3, 4, 5, 6, 2,
            8, 2, 6, 1, 9, 5, 3, 4, 7,
            3, 7, 4, 6, 8, 2, 9, 1, 5,
            9, 5, 1, 7, 4, 3, 6, 2, 8,
            5, 1, 9, 3, 2, 6, 8, 7, 4,
            2, 4, 8, 9, 5, 7, 1, 3, 6,
            7, 6, 3, 4, 1, 8, 2, 5, 9,
        ],
    ),
    (
        [
            0, 2, 0, 6, 0, 8, 0, 0, 0,
            5, 8, 0, 0, 0, 9, 7, 0, 0,
            0, 0, 0, 0, 4, 0, 0, 0, 0,
            3, 7, 0, 0, 0, 0, 5, 0, 0,
            6, 0, 0, 0, 0, 0, 0, 0, 4,
            0, 0, 8, 0, 0, 0, 0, 1, 3,
            0, 0, 0, 0, 2, 0, 0, 0, 0,
            0, 0, 9, 8, 0, 0, 0, 3, 6,
            0, 0, 0, 3, 0, 6, 0, 9, 0,
        ],
        [
            1, 2, 3, 6, 7, 8, 9, 4, 5,
            5, 8, 4, 2, 3, 9, 7, 6, 1,
            9, 6, 7, 1, 4, 5, 3, 2, 8,
            3, 7, 2, 4, 6, 1, 5, 8, 9,
            6, 9, 1, 5, 8, 3, 2, 7, 4,
            4, 5, 8, 7, 9, 2, 6, 1, 3,
            8, 3, 6, 9, 2, 4, 1, 5, 7,
            2, 1, 9, 8, 5, 7, 4, 3, 6,
            7, 4, 5, 3, 1, 6, 8, 9, 2,
        ],
    ),
];

pub struct SudokuModule {
    puzzle_idx: usize,
    fixed: [u8; 81],
    board: [u8; 81],
    solution: [u8; 81],
    selected: Option<(usize, usize)>,
    status: String,
    initialized: bool,
}

impl Default for SudokuModule {
    fn default() -> Self {
        let (fixed, solution) = PUZZLES[0];
        Self {
            puzzle_idx: 0,
            fixed,
            board: fixed,
            solution,
            selected: Some((0, 2)),
            status: "Click a cell on the board, then click 1-9 to fill it.".to_owned(),
            initialized: false,
        }
    }
}

impl SudokuModule {
    const ORIGIN_X: f32 = 16.0;
    const ORIGIN_Y: f32 = 16.0;
    const CELL: f32 = 38.0;

    fn load_puzzle(&mut self, idx: usize) {
        self.puzzle_idx = idx % PUZZLES.len();
        let (fixed, solution) = PUZZLES[self.puzzle_idx];
        self.fixed = fixed;
        self.board = fixed;
        self.solution = solution;
        self.selected = None;
        self.status = format!("Puzzle #{} loaded. Click a cell to play!", self.puzzle_idx + 1);
    }

    fn has_conflict(&self, r: usize, c: usize) -> bool {
        let v = self.board[r * 9 + c];
        if v == 0 {
            return false;
        }
        for i in 0..9 {
            if i != c && self.board[r * 9 + i] == v {
                return true;
            }
            if i != r && self.board[i * 9 + c] == v {
                return true;
            }
        }
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for rr in br..br + 3 {
            for cc in bc..bc + 3 {
                if (rr != r || cc != c) && self.board[rr * 9 + cc] == v {
                    return true;
                }
            }
        }
        false
    }

    fn render_commands(&self) -> String {
        let mut out = String::new();
        let ox = Self::ORIGIN_X;
        let oy = Self::ORIGIN_Y;
        let cell = Self::CELL;
        let size = cell * 9.0;

        // Board background
        out.push_str(&format!("rect {} {} {} {} 248 250 252\n", ox, oy, size, size));

        // Subtle 3x3 alternating tint + selection/conflict highlights
        for r in 0..9 {
            for c in 0..9 {
                let x = ox + c as f32 * cell;
                let y = oy + r as f32 * cell;
                let is_sel = self.selected == Some((r, c));
                let is_same_rc = self.selected.is_some_and(|(sr, sc)| sr == r || sc == c);
                let alt_box = ((r / 3) + (c / 3)) % 2 == 1;

                if is_sel {
                    out.push_str(&format!("rect {} {} {} {} 186 224 255\n", x, y, cell, cell));
                } else if self.has_conflict(r, c) {
                    out.push_str(&format!("rect {} {} {} {} 254 202 202\n", x, y, cell, cell));
                } else if is_same_rc {
                    out.push_str(&format!("rect {} {} {} {} 232 242 252\n", x, y, cell, cell));
                } else if alt_box {
                    out.push_str(&format!("rect {} {} {} {} 238 241 246\n", x, y, cell, cell));
                }
            }
        }

        // Grid lines (bold on 3x3 borders)
        for i in 0..=9 {
            let p = i as f32 * cell;
            let bold = i % 3 == 0;
            let (r, g, b) = if bold { (30, 41, 59) } else { (160, 174, 192) };
            out.push_str(&format!("line {} {} {} {} {} {} {}\n", ox + p, oy, ox + p, oy + size, r, g, b));
            out.push_str(&format!("line {} {} {} {} {} {} {}\n", ox, oy + p, ox + size, oy + p, r, g, b));
            if bold {
                out.push_str(&format!("line {} {} {} {} {} {} {}\n", ox + p + 1.0, oy, ox + p + 1.0, oy + size, r, g, b));
                out.push_str(&format!("line {} {} {} {} {} {} {}\n", ox, oy + p + 1.0, ox + size, oy + p + 1.0, r, g, b));
            }
        }

        // Digits
        for r in 0..9 {
            for c in 0..9 {
                let v = self.board[r * 9 + c];
                if v != 0 {
                    let x = ox + c as f32 * cell + 13.0;
                    let y = oy + r as f32 * cell + 10.0;
                    let (cr, cg, cb) = if self.has_conflict(r, c) {
                        (200, 30, 30)
                    } else if self.fixed[r * 9 + c] != 0 {
                        (20, 28, 42)
                    } else {
                        (37, 99, 235)
                    };
                    out.push_str(&format!("ctext {} {} {} {} {} {}\n", x, y, cr, cg, cb, v));
                }
            }
        }

        out
    }

    fn sync_bus(&self, bus: &mut DataBus) {
        bus.strings.insert("sudoku.commands".to_owned(), self.render_commands());
        bus.strings.insert("sudoku.status".to_owned(), self.status.clone());
    }
}

impl MiniModule for SudokuModule {
    fn name(&self) -> &'static str {
        "Sudoku Engine"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if !self.initialized {
            self.initialized = true;
            self.sync_bus(bus);
        }

        let mut changed = false;

        if bus.triggered("sudoku.clicked") {
            let mx = bus.floats.get("canvas.mouse_x").copied().unwrap_or(-1.0);
            let my = bus.floats.get("canvas.mouse_y").copied().unwrap_or(-1.0);
            let gx = (mx - Self::ORIGIN_X) / Self::CELL;
            let gy = (my - Self::ORIGIN_Y) / Self::CELL;
            if gx >= 0.0 && gx < 9.0 && gy >= 0.0 && gy < 9.0 {
                let r = gy as usize;
                let c = gx as usize;
                self.selected = Some((r, c));
                self.status = if self.fixed[r * 9 + c] != 0 {
                    format!("Cell ({}, {}) is a fixed clue.", r + 1, c + 1)
                } else {
                    format!("Selected cell ({}, {}). Pick 1-9 or Erase.", r + 1, c + 1)
                };
                changed = true;
            }
        }

        for n in 1u8..=9 {
            let ev = format!("sudoku.set_{}", n);
            if bus.triggered(&ev) {
                if let Some((r, c)) = self.selected {
                    if self.fixed[r * 9 + c] == 0 {
                        self.board[r * 9 + c] = n;
                        if self.board == self.solution {
                            self.status = "Solved! Every row, column, and 3x3 box is valid!".to_owned();
                        } else if self.has_conflict(r, c) {
                            self.status = format!("Conflict placing {} at ({}, {}).", n, r + 1, c + 1);
                        } else {
                            self.status = format!("Placed {} at ({}, {}).", n, r + 1, c + 1);
                        }
                        changed = true;
                    }
                }
            }
        }

        if bus.triggered("sudoku.erase") {
            if let Some((r, c)) = self.selected {
                if self.fixed[r * 9 + c] == 0 {
                    self.board[r * 9 + c] = 0;
                    self.status = format!("Cleared cell ({}, {}).", r + 1, c + 1);
                    changed = true;
                }
            }
        }

        if bus.triggered("sudoku.hint") {
            let target = self
                .selected
                .filter(|&(r, c)| self.board[r * 9 + c] != self.solution[r * 9 + c])
                .or_else(|| {
                    (0..81)
                        .find(|&i| self.board[i] != self.solution[i])
                        .map(|i| (i / 9, i % 9))
                });
            if let Some((r, c)) = target {
                self.board[r * 9 + c] = self.solution[r * 9 + c];
                self.selected = Some((r, c));
                self.status = format!("Hint: placed {} at ({}, {}).", self.solution[r * 9 + c], r + 1, c + 1);
                changed = true;
            }
        }

        if bus.triggered("sudoku.check") {
            let empty = self.board.iter().filter(|&&v| v == 0).count();
            let wrong = (0..81)
                .filter(|&i| self.board[i] != 0 && self.board[i] != self.solution[i])
                .count();
            self.status = if empty == 0 && wrong == 0 {
                "Perfect! Puzzle solved!".to_owned()
            } else {
                format!("{} empty cell(s), {} incorrect entry(s).", empty, wrong)
            };
            changed = true;
        }

        if bus.triggered("sudoku.new") {
            self.load_puzzle(self.puzzle_idx + 1);
            changed = true;
        }

        if changed {
            self.sync_bus(bus);
        }
    }
}
