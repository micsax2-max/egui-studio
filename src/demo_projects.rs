use crate::model::{
    CanvasNode, MenuItemSpec, MenuSpec, ProjectFile, TextAlign, WidgetNode,
};
use crate::theme_editor::ThemeConfig;

fn next(id: &mut usize) -> usize {
    let cur = *id;
    *id += 1;
    cur
}

/// 1. Classic Desktop Calculator (Freeform (x, y) Keypad + History Sidebar)
pub fn build_calculator_project() -> ProjectFile {
    let mut id = 1usize;
    let mut nodes = Vec::new();

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::TopMenuBar {
            brand: "Calculator".to_owned(),
            menus: vec![MenuSpec {
                title: "Edit".to_owned(),
                items: vec![
                    MenuItemSpec {
                        label: "Clear".to_owned(),
                        action_fn: "calc.clear".to_owned(),
                    },
                    MenuItemSpec {
                        label: "Clear History".to_owned(),
                        action_fn: "calc.clear_history".to_owned(),
                    },
                ],
            }],
            quick_actions: vec![MenuItemSpec {
                label: "C Clear".to_owned(),
                action_fn: "calc.clear".to_owned(),
            }],
            right_actions: Vec::new(),
        },
    ));

    // History SidePanel
    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::SidePanel {
            id: "calc_history_panel".to_owned(),
            is_left: false,
            default_width: 210.0,
            children: vec![
                CanvasNode::new(
                    next(&mut id),
                    WidgetNode::Heading {
                        text: "History".to_owned(),
                    },
                ),
                CanvasNode::new(
                    next(&mut id),
                    WidgetNode::ListView {
                        label: String::new(),
                        items_var: "calc.history".to_owned(),
                        selected_var: "calc.selected_hist".to_owned(),
                        on_select_event: String::new(),
                        max_height: 300.0,
                    },
                ),
                CanvasNode::new(
                    next(&mut id),
                    WidgetNode::Button {
                        label: "Clear History".to_owned(),
                        action_fn: "calc.clear_history".to_owned(),
                    },
                ),
            ],
        },
    ));

    // Pending expression line
    let mut expr_node = CanvasNode::new(
        next(&mut id),
        WidgetNode::TextInput {
            label: String::new(),
            state_var: "calc.expr".to_owned(),
            hint: String::new(),
            multiline: false,
            code_editor: true,
        },
    )
    .at(24.0, 16.0, 296.0, 0.0);
    expr_node.text_style.align = TextAlign::Right;
    nodes.push(expr_node);

    // Main calculator display (right-aligned, bold, larger font)
    let mut disp_node = CanvasNode::new(
        next(&mut id),
        WidgetNode::TextInput {
            label: String::new(),
            state_var: "calc.display".to_owned(),
            hint: "0".to_owned(),
            multiline: false,
            code_editor: true,
        },
    )
    .at(24.0, 48.0, 296.0, 0.0);
    disp_node.text_style.align = TextAlign::Right;
    disp_node.text_style.bold = true;
    disp_node.text_style.font_size = 24.0;
    nodes.push(disp_node);

    // 5x4 Freeform Button Grid
    let rows: [[(&str, &str, Option<[u8; 3]>); 4]; 5] = [
        [
            ("C", "calc.clear", Some([248, 113, 113])),
            ("DEL", "calc.back", None),
            ("%", "calc.pct", None),
            ("/", "calc.div", Some([96, 165, 250])),
        ],
        [
            ("7", "calc.7", None),
            ("8", "calc.8", None),
            ("9", "calc.9", None),
            ("x", "calc.mul", Some([96, 165, 250])),
        ],
        [
            ("4", "calc.4", None),
            ("5", "calc.5", None),
            ("6", "calc.6", None),
            ("-", "calc.sub", Some([96, 165, 250])),
        ],
        [
            ("1", "calc.1", None),
            ("2", "calc.2", None),
            ("3", "calc.3", None),
            ("+", "calc.add", Some([96, 165, 250])),
        ],
        [
            ("+/-", "calc.sign", None),
            ("0", "calc.0", None),
            (".", "calc.dot", None),
            ("=", "calc.eq", Some([74, 222, 128])),
        ],
    ];

    for (r, row) in rows.iter().enumerate() {
        for (c, &(label, ev, color)) in row.iter().enumerate() {
            let x = 24.0 + c as f32 * 76.0;
            let y = 96.0 + r as f32 * 52.0;
            let mut btn = CanvasNode::new(
                next(&mut id),
                WidgetNode::Button {
                    label: label.to_owned(),
                    action_fn: ev.to_owned(),
                },
            )
            .at(x, y, 68.0, 44.0);
            btn.text_color = color;
            btn.text_style.bold = true;
            btn.text_style.font_size = 16.0;
            nodes.push(btn);
        }
    }

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::BottomBar {
            left_text: "Calculator Demo".to_owned(),
            status_var: "calc.expr".to_owned(),
            right_text: "Switch to Test mode to calculate!".to_owned(),
            actions: Vec::new(),
        },
    ));

    ProjectFile {
        next_id: id,
        nodes,
        theme: ThemeConfig::midnight_dark(),
        enabled_modules: vec!["calculator_engine".to_owned()],
        assets: Vec::new(),
        extra_deps: Vec::new(),
    }
}

/// 2. Playable 9x9 Sudoku (Canvas Board + Number Pad + Hint/Check/New Puzzle)
pub fn build_sudoku_project() -> ProjectFile {
    let mut id = 1usize;
    let mut nodes = Vec::new();

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::TopMenuBar {
            brand: "Sudoku".to_owned(),
            menus: vec![MenuSpec {
                title: "Game".to_owned(),
                items: vec![
                    MenuItemSpec {
                        label: "New Puzzle".to_owned(),
                        action_fn: "sudoku.new".to_owned(),
                    },
                    MenuItemSpec {
                        label: "Hint".to_owned(),
                        action_fn: "sudoku.hint".to_owned(),
                    },
                    MenuItemSpec {
                        label: "Check Board".to_owned(),
                        action_fn: "sudoku.check".to_owned(),
                    },
                ],
            }],
            quick_actions: vec![
                MenuItemSpec {
                    label: "New Puzzle".to_owned(),
                    action_fn: "sudoku.new".to_owned(),
                },
                MenuItemSpec {
                    label: "Hint".to_owned(),
                    action_fn: "sudoku.hint".to_owned(),
                },
                MenuItemSpec {
                    label: "Check".to_owned(),
                    action_fn: "sudoku.check".to_owned(),
                },
            ],
            right_actions: Vec::new(),
        },
    ));

    // Board Canvas on the left
    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Canvas {
                id: "sudoku_board".to_owned(),
                commands_var: "sudoku.commands".to_owned(),
                click_event: "sudoku.clicked".to_owned(),
                height: 376.0,
                show_grid: false,
            },
        )
        .at(16.0, 16.0, 376.0, 376.0),
    );

    // Number Pad heading & 3x3 buttons on the right
    let mut pad_head = CanvasNode::new(
        next(&mut id),
        WidgetNode::Heading {
            text: "Number Pad".to_owned(),
        },
    )
    .at(416.0, 24.0, 180.0, 0.0);
    pad_head.text_style.bold = true;
    nodes.push(pad_head);

    for n in 1u8..=9 {
        let idx = (n - 1) as usize;
        let r = idx / 3;
        let c = idx % 3;
        let mut btn = CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: n.to_string(),
                action_fn: format!("sudoku.set_{}", n),
            },
        )
        .at(416.0 + c as f32 * 60.0, 64.0 + r as f32 * 52.0, 52.0, 44.0);
        btn.text_style.bold = true;
        btn.text_style.font_size = 17.0;
        nodes.push(btn);
    }

    // Action buttons under the Number Pad
    let mut erase_btn = CanvasNode::new(
        next(&mut id),
        WidgetNode::Button {
            label: "Erase Cell".to_owned(),
            action_fn: "sudoku.erase".to_owned(),
        },
    )
    .at(416.0, 228.0, 172.0, 36.0);
    erase_btn.text_color = Some([239, 68, 68]);
    nodes.push(erase_btn);

    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: "Hint".to_owned(),
                action_fn: "sudoku.hint".to_owned(),
            },
        )
        .at(416.0, 272.0, 82.0, 36.0),
    );

    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: "Check".to_owned(),
                action_fn: "sudoku.check".to_owned(),
            },
        )
        .at(506.0, 272.0, 82.0, 36.0),
    );

    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: "Next Puzzle".to_owned(),
                action_fn: "sudoku.new".to_owned(),
            },
        )
        .at(416.0, 316.0, 172.0, 36.0),
    );

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::BottomBar {
            left_text: "Sudoku".to_owned(),
            status_var: "sudoku.status".to_owned(),
            right_text: "Click a cell in Test mode, then pick 1-9".to_owned(),
            actions: Vec::new(),
        },
    ));

    ProjectFile {
        next_id: id,
        nodes,
        theme: ThemeConfig::clean_light(),
        enabled_modules: vec!["sudoku_engine".to_owned()],
        assets: Vec::new(),
        extra_deps: Vec::new(),
    }
}

/// 3. Classic Microsoft Patience (Klondike Solitaire) on a Green-Felt Canvas
pub fn build_patience_project() -> ProjectFile {
    let mut id = 1usize;
    let mut nodes = Vec::new();

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::TopMenuBar {
            brand: "Patience Solitaire".to_owned(),
            menus: vec![MenuSpec {
                title: "Game".to_owned(),
                items: vec![
                    MenuItemSpec {
                        label: "New Deal".to_owned(),
                        action_fn: "patience.new_deal".to_owned(),
                    },
                    MenuItemSpec {
                        label: "Auto-Foundation".to_owned(),
                        action_fn: "patience.auto".to_owned(),
                    },
                ],
            }],
            quick_actions: vec![
                MenuItemSpec {
                    label: "New Deal".to_owned(),
                    action_fn: "patience.new_deal".to_owned(),
                },
                MenuItemSpec {
                    label: "Auto-Foundation".to_owned(),
                    action_fn: "patience.auto".to_owned(),
                },
            ],
            right_actions: Vec::new(),
        },
    ));

    // Score readout bar
    let mut score_box = CanvasNode::new(
        next(&mut id),
        WidgetNode::TextInput {
            label: String::new(),
            state_var: "patience.score".to_owned(),
            hint: "Score: 0  |  Moves: 0".to_owned(),
            multiline: false,
            code_editor: true,
        },
    )
    .at(16.0, 12.0, 240.0, 0.0);
    score_box.text_style.bold = true;
    nodes.push(score_box);

    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: "Auto-Foundation".to_owned(),
                action_fn: "patience.auto".to_owned(),
            },
        )
        .at(272.0, 12.0, 136.0, 26.0),
    );

    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Button {
                label: "New Deal".to_owned(),
                action_fn: "patience.new_deal".to_owned(),
            },
        )
        .at(416.0, 12.0, 96.0, 26.0),
    );

    // Classic Green-Felt Solitaire Table Canvas
    nodes.push(
        CanvasNode::new(
            next(&mut id),
            WidgetNode::Canvas {
                id: "patience_table".to_owned(),
                commands_var: "patience.commands".to_owned(),
                click_event: "patience.clicked".to_owned(),
                height: 440.0,
                show_grid: false,
            },
        )
        .at(16.0, 48.0, 560.0, 440.0),
    );

    nodes.push(CanvasNode::new(
        next(&mut id),
        WidgetNode::BottomBar {
            left_text: "Patience".to_owned(),
            status_var: "patience.status".to_owned(),
            right_text: "S=Spades H=Hearts C=Clubs D=Diamonds".to_owned(),
            actions: Vec::new(),
        },
    ));

    ProjectFile {
        next_id: id,
        nodes,
        theme: ThemeConfig::warm_slate(),
        enabled_modules: vec!["patience_engine".to_owned()],
        assets: Vec::new(),
        extra_deps: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::generate_rust_code;
    use std::fs;
    use std::path::Path;

    #[test]
    fn write_and_verify_demo_projects() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects");
        fs::create_dir_all(&dir).expect("create projects dir");

        for (file, proj) in [
            ("calculator.json", build_calculator_project()),
            ("sudoku.json", build_sudoku_project()),
            ("patience_solitaire.json", build_patience_project()),
        ] {
            let json = serde_json::to_string_pretty(&proj).expect("serialize project");
            fs::write(dir.join(file), &json).expect("write project json");

            // Round-trip deserialize & verify codegen succeeds
            let loaded: ProjectFile = serde_json::from_str(&json).expect("deserialize project");
            let code = generate_rust_code(&loaded.nodes, &loaded.assets);
            assert!(code.contains("pub fn render_ui"), "{} codegen missing render_ui", file);
        }
    }
}
