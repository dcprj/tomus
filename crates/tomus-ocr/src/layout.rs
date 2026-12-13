//! Ordenação geométrica de caixas OCR (reading order: y_mid, x0)

use super::OcrBox;

/// Ordena caixas por reading order natural:
/// 1. Linhas (agrupadas por y_mid com tolerância)
/// 2. Dentro da linha: esquerda para direita (x0)
pub fn sort_reading_order(boxes: &mut [OcrBox]) {
    if boxes.len() <= 1 {
        return;
    }

    // Primeiro: agrupar em linhas baseado em y_mid
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut assigned = vec![false; boxes.len()];

    for i in 0..boxes.len() {
        if assigned[i] { continue; }

        let box_i = &boxes[i];
        let y_mid_i = box_i.y + box_i.height / 2;
        let height_i = box_i.height;

        let mut line = vec![i];
        assigned[i] = true;

        // Procurar caixas na mesma linha (mesmo y_mid ± altura/2)
        for j in (i+1)..boxes.len() {
            if assigned[j] { continue; }
            let box_j = &boxes[j];
            let y_mid_j = box_j.y + box_j.height / 2;
            let height_j = box_j.height;

            let avg_height = (height_i + height_j) / 2;
            let y_diff = (y_mid_i as i32 - y_mid_j as i32).abs();

            if y_diff <= (avg_height / 2) as i32 {
                line.push(j);
                assigned[j] = true;
            }
        }

        // Ordenar linha por x (esquerda para direita)
        line.sort_by_key(|&idx| boxes[idx].x);
        lines.push(line);
    }

    // Ordenar linhas por y_mid (topo para baixo)
    lines.sort_by_key(|line| {
        let first = &boxes[line[0]];
        first.y + first.height / 2
    });

    // Reconstruir array ordenado
    let mut sorted = Vec::with_capacity(boxes.len());
    for line in lines {
        for idx in line {
            sorted.push(boxes[idx].clone());
        }
    }

    boxes.clone_from_slice(&sorted);
}

/// Converte caixas ordenadas para texto com quebras de linha apropriadas
pub fn boxes_to_text(boxes: &[OcrBox]) -> String {
    if boxes.is_empty() {
        return String::new();
    }

    let mut text = String::new();
    let mut prev_y_mid: Option<u32> = None;
    let mut prev_height: Option<u32> = None;

    for (i, box_item) in boxes.iter().enumerate() {
        let y_mid = box_item.y + box_item.height / 2;

        if i > 0 {
            let should_break = if let (Some(prev_mid), Some(prev_h)) = (prev_y_mid, prev_height) {
                let y_diff = (y_mid as i32 - prev_mid as i32).abs();
                y_diff > (prev_h / 2) as i32
            } else {
                false
            };

            if should_break {
                text.push('\n');
            } else {
                text.push(' ');
            }
        }

        text.push_str(&box_item.text);
        prev_y_mid = Some(y_mid);
        prev_height = Some(box_item.height);
    }

    text
}

/// Agrupa caixas em linhas lógicas
pub fn group_into_lines(boxes: &[OcrBox]) -> Vec<Vec<&OcrBox>> {
    if boxes.is_empty() {
        return vec![];
    }

    let mut lines: Vec<Vec<&OcrBox>> = Vec::new();
    let mut current_line = vec![&boxes[0]];

    for box_item in &boxes[1..] {
        let last = current_line.last().unwrap();
        let y_mid_last = last.y + last.height / 2;
        let y_mid_curr = box_item.y + box_item.height / 2;
        let avg_height = (last.height + box_item.height) / 2;

        let y_diff = (y_mid_curr as i32 - y_mid_last as i32).abs();

        if y_diff <= (avg_height / 2) as i32 {
            // Mesma linha
            current_line.push(box_item);
        } else {
            // Nova linha
            lines.push(current_line);
            current_line = vec![box_item];
        }
    }

    if !current_line.is_empty() {
        lines.push(current_line);
    }

    // Ordenar cada linha por x
    for line in &mut lines {
        line.sort_by_key(|b| b.x);
    }

    lines
}

/// Calcula bounding box que engloba todas as caixas
pub fn bounding_box(boxes: &[OcrBox]) -> Option<(u32, u32, u32, u32)> {
    if boxes.is_empty() {
        return None;
    }

    let min_x = boxes.iter().map(|b| b.x).min().unwrap();
    let min_y = boxes.iter().map(|b| b.y).min().unwrap();
    let max_x = boxes.iter().map(|b| b.x + b.width).max().unwrap();
    let max_y = boxes.iter().map(|b| b.y + b.height).max().unwrap();

    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

/// Filtra caixas por confiança mínima
pub fn filter_by_confidence(boxes: &[OcrBox], min_confidence: f32) -> Vec<OcrBox> {
    boxes.iter()
        .filter(|b| b.confidence >= min_confidence)
        .cloned()
        .collect()
}

/// Remove caixas duplicadas/sobrepostas (NMS simplificado)
pub fn non_max_suppression(boxes: &[OcrBox], iou_threshold: f32) -> Vec<OcrBox> {
    if boxes.is_empty() {
        return vec![];
    }

    // Ordenar por confiança decrescente
    let mut sorted: Vec<_> = boxes.iter().cloned().collect();
    sorted.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());

    let mut keep = Vec::new();

    for box_item in sorted {
        let mut suppress = false;
        for kept in &keep {
            if calculate_iou(&box_item, kept) > iou_threshold {
                suppress = true;
                break;
            }
        }
        if !suppress {
            keep.push(box_item);
        }
    }

    keep
}

/// Calcula IoU (Intersection over Union) entre duas caixas
fn calculate_iou(a: &OcrBox, b: &OcrBox) -> f32 {
    let a_left = a.x;
    let a_top = a.y;
    let a_right = a.x + a.width;
    let a_bottom = a.y + a.height;

    let b_left = b.x;
    let b_top = b.y;
    let b_right = b.x + b.width;
    let b_bottom = b.y + b.height;

    let inter_left = a_left.max(b_left);
    let inter_top = a_top.max(b_top);
    let inter_right = a_right.min(b_right);
    let inter_bottom = a_bottom.min(b_bottom);

    if inter_left >= inter_right || inter_top >= inter_bottom {
        return 0.0;
    }

    let inter_area = (inter_right - inter_left) * (inter_bottom - inter_top);
    let a_area = a.width * a.height;
    let b_area = b.width * b.height;
    let union_area = a_area + b_area - inter_area;

    inter_area as f32 / union_area as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(x: u32, y: u32, w: u32, h: u32, text: &str) -> OcrBox {
        OcrBox {
            text: text.to_string(),
            confidence: 0.9,
            x, y, width: w, height: h,
        }
    }

    #[test]
    fn test_sort_reading_order_same_line() {
        let mut boxes = vec![
            make_box(100, 50, 50, 20, "World"),
            make_box(10, 50, 50, 20, "Hello"),
        ];
        sort_reading_order(&mut boxes);
        assert_eq!(boxes[0].text, "Hello");
        assert_eq!(boxes[1].text, "World");
    }

    #[test]
    fn test_sort_reading_order_multiple_lines() {
        let mut boxes = vec![
            make_box(10, 100, 50, 20, "Line2"),
            make_box(100, 50, 50, 20, "World"),
            make_box(10, 50, 50, 20, "Hello"),
        ];
        sort_reading_order(&mut boxes);
        assert_eq!(boxes[0].text, "Hello");
        assert_eq!(boxes[1].text, "World");
        assert_eq!(boxes[2].text, "Line2");
    }

    #[test]
    fn test_boxes_to_text() {
        let boxes = vec![
            make_box(10, 50, 50, 20, "Hello"),
            make_box(100, 50, 50, 20, "World"),
            make_box(10, 100, 50, 20, "Line2"),
        ];
        let text = boxes_to_text(&boxes);
        assert_eq!(text, "Hello World\nLine2");
    }

    #[test]
    fn test_group_into_lines() {
        let boxes = vec![
            make_box(10, 50, 50, 20, "A"),
            make_box(100, 50, 50, 20, "B"),
            make_box(10, 100, 50, 20, "C"),
        ];
        let lines = group_into_lines(&boxes);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].len(), 2);
        assert_eq!(lines[1].len(), 1);
    }

    #[test]
    fn test_calculate_iou() {
        let a = make_box(0, 0, 10, 10, "");
        let b = make_box(5, 5, 10, 10, "");
        let iou = calculate_iou(&a, &b);
        // Intersection: 5x5=25, Union: 100+100-25=175, IoU=25/175≈0.143
        assert!((iou - 0.143).abs() < 0.01);
    }

    #[test]
    fn test_non_max_suppression() {
        let boxes = vec![
            make_box(0, 0, 10, 10, "A"),  // conf 0.9
            make_box(2, 2, 10, 10, "B"),  // conf 0.8, overlaps with A
            make_box(50, 50, 10, 10, "C"), // conf 0.7, no overlap
        ];
        let result = non_max_suppression(&boxes, 0.3);
        assert_eq!(result.len(), 2); // A and C kept, B suppressed
        assert_eq!(result[0].text, "A");
        assert_eq!(result[1].text, "C");
    }
}