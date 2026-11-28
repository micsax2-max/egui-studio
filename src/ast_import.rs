use crate::model::{sanitize_ident, CanvasNode, MenuItemSpec, MenuSpec, WidgetNode};
use syn::visit::Visit;
use syn::{Expr, ExprCall, ExprClosure, ExprIf, ExprLit, ExprMethodCall, ExprRange, ExprReference, ExprUnary, Lit, UnOp};

/// Parses a Rust source file with `syn` and reconstructs an `egui` `WidgetNode` tree.
pub fn import_from_rust_source(source: &str, start_id: usize) -> Result<(Vec<CanvasNode>, usize), String> {
    let file = syn::parse_file(source).map_err(|e| format!("Rust parse error: {}", e))?;
    let mut importer = AstImporter {
        next_id: start_id.max(1),
        nodes: Vec::new(),
    };
    importer.visit_file(&file);
    Ok((importer.nodes, importer.next_id))
}

struct AstImporter {
    next_id: usize,
    nodes: Vec<CanvasNode>,
}

impl AstImporter {
    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn make_node(&mut self, widget: WidgetNode) -> CanvasNode {
        CanvasNode::new(self.alloc_id(), widget)
    }

    fn parse_closure_body(&mut self, closure: &ExprClosure) -> Vec<CanvasNode> {
        let mut sub = AstImporter {
            next_id: self.next_id,
            nodes: Vec::new(),
        };
        sub.visit_expr(&closure.body);
        self.next_id = sub.next_id;
        sub.nodes
    }

    fn parse_menu_bar(&mut self, closure: &ExprClosure) -> Vec<MenuSpec> {
        struct MenuCollector {
            menus: Vec<MenuSpec>,
        }
        impl<'ast> Visit<'ast> for MenuCollector {
            fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
                if node.method == "menu_button" {
                    let title = node
                        .args
                        .first()
                        .and_then(extract_str_lit)
                        .unwrap_or_else(|| "Menu".to_owned());
                    let mut items = Vec::new();
                    if let Some(Expr::Closure(c)) = node.args.iter().nth(1) {
                        collect_menu_items(&c.body, &mut items);
                    }
                    self.menus.push(MenuSpec { title, items });
                    return;
                }
                syn::visit::visit_expr_method_call(self, node);
            }
        }
        let mut collector = MenuCollector { menus: Vec::new() };
        collector.visit_expr(&closure.body);
        collector.menus
    }
}

fn collect_menu_items(expr: &Expr, items: &mut Vec<MenuItemSpec>) {
    struct ItemCollector<'a> {
        items: &'a mut Vec<MenuItemSpec>,
    }
    impl<'ast, 'a> Visit<'ast> for ItemCollector<'a> {
        fn visit_expr_if(&mut self, node: &'ast ExprIf) {
            if let Some(label) = extract_button_clicked_label(&node.cond) {
                let action_fn = extract_first_action_call(&node.then_branch)
                    .unwrap_or_else(|| format!("on_{}", sanitize_ident(&label)));
                self.items.push(MenuItemSpec { label, action_fn });
                return;
            }
            syn::visit::visit_expr_if(self, node);
        }
    }
    let mut c = ItemCollector { items };
    c.visit_expr(expr);
}

impl<'ast> Visit<'ast> for AstImporter {
    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        // Recognize `if ui.button("Label").clicked() { actions.foo(); }`
        if let Some(label) = extract_button_clicked_label(&node.cond) {
            let action_fn = extract_first_action_call(&node.then_branch)
                .unwrap_or_else(|| format!("on_{}", sanitize_ident(&label)));
            let n = self.make_node(WidgetNode::Button { label, action_fn });
            self.nodes.push(n);
            return;
        }
        syn::visit::visit_expr_if(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        let method = node.method.to_string();

        match method.as_str() {
            // `...show(ctx_or_ui, |ui| { ... })`
            "show" => {
                if let Some(Expr::Closure(closure)) = node.args.last() {
                    if let Some((base_name, base_args, chain)) = unwind_builder_chain(&node.receiver) {
                        match base_name.as_str() {
                            "TopBottomPanel::top" => {
                                let menus = self.parse_menu_bar(closure);
                                if !menus.is_empty() {
                                    let n = self.make_node(WidgetNode::TopMenuBar {
                                        brand: String::new(),
                                        menus,
                                        quick_actions: Vec::new(),
                                        right_actions: Vec::new(),
                                    });
                                    self.nodes.push(n);
                                    return;
                                }
                            }
                            "SidePanel::left" | "SidePanel::right" => {
                                let is_left = base_name.ends_with("left");
                                let id = base_args
                                    .first()
                                    .and_then(|e| extract_str_lit(e))
                                    .unwrap_or_else(|| "side_panel".to_owned());
                                let default_width = find_chain_f32(&chain, "default_width").unwrap_or(200.0);
                                let children = self.parse_closure_body(closure);
                                let n = self.make_node(WidgetNode::SidePanel {
                                    id,
                                    is_left,
                                    default_width,
                                    children,
                                });
                                self.nodes.push(n);
                                return;
                            }
                            "Window::new" => {
                                let title = base_args
                                    .first()
                                    .and_then(|e| extract_str_lit(e))
                                    .unwrap_or_else(|| "Window".to_owned());
                                let open_var = find_chain_state_var(&chain, "open")
                                    .unwrap_or_else(|| format!("show_{}", sanitize_ident(&title)));
                                let children = self.parse_closure_body(closure);
                                let n = self.make_node(WidgetNode::Window {
                                    title,
                                    open_var,
                                    children,
                                });
                                self.nodes.push(n);
                                return;
                            }
                            "CentralPanel::default" => {
                                let mut children = self.parse_closure_body(closure);
                                self.nodes.append(&mut children);
                                return;
                            }
                            "ScrollArea::vertical"
                            | "ScrollArea::both"
                            | "ScrollArea::horizontal"
                            | "ScrollArea::new" => {
                                let (horizontal, vertical) = match base_name.as_str() {
                                    "ScrollArea::horizontal" => (true, false),
                                    "ScrollArea::both" => (true, true),
                                    "ScrollArea::new" => base_args
                                        .first()
                                        .and_then(|e| extract_bool_pair(e))
                                        .unwrap_or((false, true)),
                                    _ => (false, true),
                                };
                                let id = find_chain_str(&chain, "id_salt")
                                    .or_else(|| find_chain_str(&chain, "id_source"))
                                    .unwrap_or_else(|| format!("scroll_{}", self.next_id));
                                let max_height = find_chain_f32(&chain, "max_height").unwrap_or(0.0);
                                let children = self.parse_closure_body(closure);
                                let n = self.make_node(WidgetNode::ScrollArea {
                                    id,
                                    vertical,
                                    horizontal,
                                    max_height,
                                    children,
                                });
                                self.nodes.push(n);
                                return;
                            }
                            "Grid::new" => {
                                let id = base_args
                                    .first()
                                    .and_then(|e| extract_str_lit(e))
                                    .unwrap_or_else(|| format!("grid_{}", self.next_id));
                                let num_columns = find_chain_usize(&chain, "num_columns").unwrap_or(2);
                                let striped = find_chain_bool(&chain, "striped").unwrap_or(true);
                                let children = self.parse_closure_body(closure);
                                let n = self.make_node(WidgetNode::Grid {
                                    id,
                                    num_columns,
                                    striped,
                                    children,
                                });
                                self.nodes.push(n);
                                return;
                            }
                            "CollapsingHeader::new" => {
                                let title = base_args
                                    .first()
                                    .and_then(|e| extract_str_lit(e))
                                    .unwrap_or_else(|| "Section".to_owned());
                                let default_open = find_chain_bool(&chain, "default_open").unwrap_or(false);
                                let children = self.parse_closure_body(closure);
                                let n = self.make_node(WidgetNode::CollapsingHeader {
                                    title,
                                    default_open,
                                    children,
                                });
                                self.nodes.push(n);
                                return;
                            }
                            _ => {}
                        }
                    }
                }
            }
            "show_ui" => {
                if let Some((base_name, base_args, _chain)) = unwind_builder_chain(&node.receiver) {
                    if base_name == "ComboBox::from_label" || base_name == "ComboBox::from_id_salt" {
                        let label = base_args
                            .first()
                            .and_then(|e| extract_str_lit(e))
                            .unwrap_or_else(|| "Select".to_owned());
                        let (state_var, options) = node
                            .args
                            .last()
                            .and_then(|e| match e {
                                Expr::Closure(c) => Some(extract_combo_info(&c.body)),
                                _ => None,
                            })
                            .unwrap_or_else(|| (format!("choice_{}", self.next_id), Vec::new()));
                        let options = if options.is_empty() {
                            vec!["Option A".to_owned(), "Option B".to_owned()]
                        } else {
                            options
                        };
                        let n = self.make_node(WidgetNode::ComboBox {
                            label,
                            state_var,
                            options,
                        });
                        self.nodes.push(n);
                        return;
                    }
                }
            }
            "horizontal" | "horizontal_wrapped" => {
                if let Some(Expr::Closure(closure)) = node.args.first() {
                    let children = self.parse_closure_body(closure);
                    // Detect the `ui.horizontal(|ui| { ui.label("..."); ui.add(TextEdit...); })` pattern
                    if children.len() == 1 {
                        if let WidgetNode::TextInput {
                            label,
                            state_var,
                            hint,
                            multiline,
                            code_editor,
                        } = &children[0].widget
                        {
                            if label.is_empty() {
                                if let Some(lbl) = find_first_ui_label(&closure.body) {
                                    let n = self.make_node(WidgetNode::TextInput {
                                        label: lbl,
                                        state_var: state_var.clone(),
                                        hint: hint.clone(),
                                        multiline: *multiline,
                                        code_editor: *code_editor,
                                    });
                                    self.nodes.push(n);
                                    return;
                                }
                            }
                        }
                    }
                    let n = self.make_node(WidgetNode::Horizontal { children });
                    self.nodes.push(n);
                    return;
                }
            }
            "vertical" => {
                if let Some(Expr::Closure(closure)) = node.args.first() {
                    let children = self.parse_closure_body(closure);
                    let n = self.make_node(WidgetNode::Vertical { children });
                    self.nodes.push(n);
                    return;
                }
            }
            "heading" => {
                if let Some(text) = node.args.first().and_then(extract_str_lit) {
                    let n = self.make_node(WidgetNode::Heading { text });
                    self.nodes.push(n);
                    return;
                }
            }
            "button" => {
                if let Some(label) = node.args.first().and_then(extract_str_lit) {
                    let action_fn = format!("on_{}", sanitize_ident(&label));
                    let n = self.make_node(WidgetNode::Button { label, action_fn });
                    self.nodes.push(n);
                    return;
                }
            }
            "checkbox" => {
                if node.args.len() >= 2 {
                    let state_var = extract_state_var(&node.args[0])
                        .unwrap_or_else(|| format!("flag_{}", self.next_id));
                    let label = extract_str_lit(&node.args[1]).unwrap_or_else(|| "Option".to_owned());
                    let n = self.make_node(WidgetNode::Switch { label, state_var });
                    self.nodes.push(n);
                    return;
                }
            }
            "text_edit_singleline" => {
                if let Some(arg0) = node.args.first() {
                    let state_var = extract_state_var(arg0)
                        .unwrap_or_else(|| format!("input_{}", self.next_id));
                    let n = self.make_node(WidgetNode::TextInput {
                        label: String::new(),
                        state_var,
                        hint: String::new(),
                        multiline: false,
                        code_editor: false,
                    });
                    self.nodes.push(n);
                    return;
                }
            }
            "add" => {
                if let Some(arg0) = node.args.first() {
                    if let Some((base_name, base_args, chain)) = unwind_builder_chain(arg0) {
                        if base_name == "TextEdit::singleline"
                            || base_name == "TextEdit::multiline"
                        {
                            let multiline = base_name == "TextEdit::multiline";
                            let code_editor = chain.iter().any(|(m, _)| m == "code_editor");
                            let state_var = base_args
                                .first()
                                .and_then(|e| extract_state_var(e))
                                .unwrap_or_else(|| format!("input_{}", self.next_id));
                            let hint = find_chain_str(&chain, "hint_text").unwrap_or_default();
                            let n = self.make_node(WidgetNode::TextInput {
                                label: String::new(),
                                state_var,
                                hint,
                                multiline,
                                code_editor,
                            });
                            self.nodes.push(n);
                            return;
                        }
                        if base_name == "Image::new" {
                            let max_width = find_chain_f32(&chain, "max_width").unwrap_or(240.0);
                            let max_height = find_chain_f32(&chain, "max_height").unwrap_or(0.0);
                            let n = self.make_node(WidgetNode::Image {
                                asset_id: format!("image_{}", self.next_id),
                                max_width,
                                max_height,
                                rounding: 0.0,
                            });
                            self.nodes.push(n);
                            return;
                        }
                        if base_name == "Slider::new" {
                            let state_var = base_args
                                .first()
                                .and_then(|e| extract_state_var(e))
                                .unwrap_or_else(|| format!("slider_{}", self.next_id));
                            let (min, max) = base_args
                                .get(1)
                                .and_then(|e| extract_f32_range(e))
                                .unwrap_or((0.0, 100.0));
                            let label = find_chain_str(&chain, "text").unwrap_or_default();
                            let n = self.make_node(WidgetNode::Slider {
                                label,
                                state_var,
                                min,
                                max,
                            });
                            self.nodes.push(n);
                            return;
                        }
                    }
                }
            }
            _ => {}
        }

        syn::visit::visit_expr_method_call(self, node);
    }
}

/// Unwinds `Foo::bar(a).baz(b).qux(c)` into `("Foo::bar", [a], [("baz", [b]), ("qux", [c])])`.
fn unwind_builder_chain<'a>(
    mut expr: &'a Expr,
) -> Option<(String, Vec<&'a Expr>, Vec<(String, Vec<&'a Expr>)>)> {
    let mut chain = Vec::new();
    loop {
        match expr {
            Expr::MethodCall(mc) => {
                let args: Vec<&'a Expr> = mc.args.iter().collect();
                chain.push((mc.method.to_string(), args));
                expr = &mc.receiver;
            }
            Expr::Call(ExprCall { func, args, .. }) => {
                if let Expr::Path(ep) = func.as_ref() {
                    let segs: Vec<String> = ep.path.segments.iter().map(|s| s.ident.to_string()).collect();
                    let name = if segs.len() >= 2 {
                        format!("{}::{}", segs[segs.len() - 2], segs[segs.len() - 1])
                    } else if segs.len() == 1 {
                        segs[0].clone()
                    } else {
                        return None;
                    };
                    chain.reverse();
                    return Some((name, args.iter().collect(), chain));
                }
                return None;
            }
            _ => return None,
        }
    }
}

fn find_chain_str(chain: &[(String, Vec<&Expr>)], method: &str) -> Option<String> {
    chain
        .iter()
        .find(|(m, _)| m == method)
        .and_then(|(_, args)| args.first())
        .and_then(|e| extract_str_lit(e))
}

fn find_chain_f32(chain: &[(String, Vec<&Expr>)], method: &str) -> Option<f32> {
    chain
        .iter()
        .find(|(m, _)| m == method)
        .and_then(|(_, args)| args.first())
        .and_then(|e| extract_f32(e))
}

fn find_chain_usize(chain: &[(String, Vec<&Expr>)], method: &str) -> Option<usize> {
    chain
        .iter()
        .find(|(m, _)| m == method)
        .and_then(|(_, args)| args.first())
        .and_then(|e| extract_usize(e))
}

fn find_chain_bool(chain: &[(String, Vec<&Expr>)], method: &str) -> Option<bool> {
    chain
        .iter()
        .find(|(m, _)| m == method)
        .and_then(|(_, args)| args.first())
        .and_then(|e| match e {
            Expr::Lit(ExprLit {
                lit: Lit::Bool(b), ..
            }) => Some(b.value),
            _ => None,
        })
}

fn find_chain_state_var(chain: &[(String, Vec<&Expr>)], method: &str) -> Option<String> {
    chain
        .iter()
        .find(|(m, _)| m == method)
        .and_then(|(_, args)| args.first())
        .and_then(|e| extract_state_var(e))
}

fn extract_str_lit(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => Some(s.value()),
        Expr::Reference(ExprReference { expr, .. }) => extract_str_lit(expr),
        _ => None,
    }
}

fn extract_f32(expr: &Expr) -> Option<f32> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Float(f), ..
        }) => f.base10_parse::<f32>().ok(),
        Expr::Lit(ExprLit {
            lit: Lit::Int(i), ..
        }) => i.base10_parse::<f32>().ok(),
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => extract_f32(expr).map(|v| -v),
        _ => None,
    }
}

fn extract_usize(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Int(i), ..
        }) => i.base10_parse::<usize>().ok(),
        _ => None,
    }
}

fn extract_bool_pair(expr: &Expr) -> Option<(bool, bool)> {
    if let Expr::Array(arr) = expr {
        if arr.elems.len() == 2 {
            let b0 = match &arr.elems[0] {
                Expr::Lit(ExprLit {
                    lit: Lit::Bool(b), ..
                }) => b.value,
                _ => return None,
            };
            let b1 = match &arr.elems[1] {
                Expr::Lit(ExprLit {
                    lit: Lit::Bool(b), ..
                }) => b.value,
                _ => return None,
            };
            return Some((b0, b1));
        }
    }
    None
}

fn extract_f32_range(expr: &Expr) -> Option<(f32, f32)> {
    if let Expr::Range(ExprRange { start, end, .. }) = expr {
        let lo = start.as_deref().and_then(extract_f32)?;
        let hi = end.as_deref().and_then(extract_f32)?;
        return Some((lo, hi));
    }
    None
}

fn extract_state_var(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Reference(ExprReference { expr, .. }) => extract_state_var(expr),
        Expr::MethodCall(mc) => {
            if mc.method == "entry" {
                if let Some(arg0) = mc.args.first() {
                    if let Some(s) = extract_str_or_to_owned(arg0) {
                        return Some(s);
                    }
                }
            }
            extract_state_var(&mc.receiver)
        }
        Expr::Field(ef) => match &ef.member {
            syn::Member::Named(ident) => Some(ident.to_string()),
            syn::Member::Unnamed(idx) => Some(format!("field_{}", idx.index)),
        },
        Expr::Path(ep) => ep.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

fn extract_str_or_to_owned(expr: &Expr) -> Option<String> {
    if let Some(s) = extract_str_lit(expr) {
        return Some(s);
    }
    if let Expr::MethodCall(mc) = expr {
        if mc.method == "to_owned" || mc.method == "to_string" {
            return extract_str_lit(&mc.receiver);
        }
    }
    None
}

fn extract_button_clicked_label(cond: &Expr) -> Option<String> {
    if let Expr::MethodCall(clicked_mc) = cond {
        if clicked_mc.method == "clicked" {
            if let Expr::MethodCall(btn_mc) = clicked_mc.receiver.as_ref() {
                if btn_mc.method == "button" {
                    return btn_mc.args.first().and_then(extract_str_lit);
                }
            }
        }
    }
    None
}

fn extract_first_action_call(block: &syn::Block) -> Option<String> {
    struct ActionFinder(Option<String>);
    impl<'ast> Visit<'ast> for ActionFinder {
        fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
            if self.0.is_none() {
                let m = node.method.to_string();
                if m == "emit" {
                    if let Some(ev) = node.args.first().and_then(extract_str_lit) {
                        self.0 = Some(ev);
                        return;
                    }
                }
                if m != "close_menu" && m != "clicked" {
                    self.0 = Some(m);
                    return;
                }
            }
            syn::visit::visit_expr_method_call(self, node);
        }
    }
    let mut finder = ActionFinder(None);
    finder.visit_block(block);
    finder.0
}

fn find_first_ui_label(expr: &Expr) -> Option<String> {
    struct LabelFinder(Option<String>);
    impl<'ast> Visit<'ast> for LabelFinder {
        fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
            if self.0.is_none() && node.method == "label" {
                self.0 = node.args.first().and_then(extract_str_lit);
                return;
            }
            syn::visit::visit_expr_method_call(self, node);
        }
    }
    let mut finder = LabelFinder(None);
    finder.visit_expr(expr);
    finder.0
}

fn extract_combo_info(expr: &Expr) -> (String, Vec<String>) {
    struct ComboFinder {
        state_var: Option<String>,
        options: Vec<String>,
    }
    impl<'ast> Visit<'ast> for ComboFinder {
        fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
            if node.method == "selectable_value" && node.args.len() >= 3 {
                if self.state_var.is_none() {
                    self.state_var = extract_state_var(&node.args[0]);
                }
                if let Some(opt) = extract_str_lit(&node.args[2]) {
                    self.options.push(opt);
                }
            }
            syn::visit::visit_expr_method_call(self, node);
        }
    }
    let mut finder = ComboFinder {
        state_var: None,
        options: Vec::new(),
    };
    finder.visit_expr(expr);
    (
        finder.state_var.unwrap_or_else(|| "selected_option".to_owned()),
        finder.options,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::generate_rust_code;

    #[test]
    fn round_trip_codegen_to_ast() {
        let sample = vec![
            CanvasNode::new(
                1,
                WidgetNode::TopMenuBar {
                    brand: "Demo App".to_owned(),
                    menus: vec![MenuSpec {
                        title: "File".to_owned(),
                        items: vec![MenuItemSpec {
                            label: "Save".to_owned(),
                            action_fn: "on_save".to_owned(),
                        }],
                    }],
                    quick_actions: Vec::new(),
                    right_actions: Vec::new(),
                },
            ),
            CanvasNode::new(
                2,
                WidgetNode::SidePanel {
                    id: "nav".to_owned(),
                    is_left: true,
                    default_width: 220.0,
                    children: vec![CanvasNode::new(
                        3,
                        WidgetNode::Heading {
                            text: "Nav".to_owned(),
                        },
                    )],
                },
            ),
            CanvasNode::new(
                4,
                WidgetNode::Window {
                    title: "Settings".to_owned(),
                    open_var: "show_settings".to_owned(),
                    children: vec![
                        CanvasNode::new(
                            5,
                            WidgetNode::Switch {
                                label: "Dark".to_owned(),
                                state_var: "dark_mode".to_owned(),
                            },
                        ),
                        CanvasNode::new(
                            6,
                            WidgetNode::Slider {
                                label: "Scale".to_owned(),
                                state_var: "scale".to_owned(),
                                min: 0.5,
                                max: 2.0,
                            },
                        ),
                    ],
                },
            ),
        ];

        let generated = generate_rust_code(&sample, &[]);
        let (parsed, _) = import_from_rust_source(&generated, 1).expect("AST import should succeed");
        assert_eq!(parsed.len(), 3);
        assert!(matches!(parsed[0].widget, WidgetNode::TopMenuBar { .. }));
        assert!(matches!(parsed[1].widget, WidgetNode::SidePanel { .. }));
        assert!(matches!(parsed[2].widget, WidgetNode::Window { .. }));
    }
}
