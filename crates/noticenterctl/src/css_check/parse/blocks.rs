use super::types::CssBlock;

pub(in super::super) fn strip_css_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut quote = None;
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            // An escaped delimiter has no effect on the enclosing string
            output.push(ch);
            output.extend(chars.next());
        } else if let Some(end) = quote {
            output.push(ch);
            if ch == end {
                quote = None;
            }
        } else if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            output.push(ch);
        } else if ch == '/' && chars.next_if_eq(&'*').is_some() {
            output.push_str("  ");
            while let Some(comment) = chars.next() {
                if comment == '*' && chars.next_if_eq(&'/').is_some() {
                    output.push_str("  ");
                    break;
                }
                // Diagnostic offsets are byte positions in the original UTF-8 file
                if matches!(comment, '\n' | '\r') {
                    output.push(comment);
                } else {
                    output.extend(std::iter::repeat_n(' ', comment.len_utf8()));
                }
            }
        } else {
            output.push(ch);
        }
    }
    output
}

pub(in super::super) fn next_css_block(
    bytes: &[u8],
    start: usize,
) -> Option<(String, String, usize)> {
    next_css_block_with_offsets(bytes, start).map(|block| (block.selector, block.block, block.next))
}

pub(in super::super) fn next_css_block_with_offsets(
    bytes: &[u8],
    start: usize,
) -> Option<CssBlock> {
    let mut selector_start = start;
    let mut block_start = start;
    let mut depth = 0usize;
    let mut parentheses = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, &byte) in bytes.iter().enumerate().skip(start) {
        if escaped {
            escaped = false;
            continue;
        }
        if byte == b'\\' {
            escaped = true;
            continue;
        }
        if let Some(end) = quote {
            if byte == end {
                quote = None;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' => parentheses = parentheses.saturating_sub(1),
            _ if parentheses > 0 => {}
            // Statement at-rules such as @define-color and @import have no block
            b';' if depth == 0 => selector_start = index + 1,
            b'{' => {
                if depth == 0 {
                    block_start = index + 1;
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some(CssBlock {
                        selector: String::from_utf8_lossy(&bytes[selector_start..block_start - 1])
                            .into_owned(),
                        block: String::from_utf8_lossy(&bytes[block_start..index]).into_owned(),
                        next: index + 1,
                        selector_start,
                        block_start,
                    });
                }
            }
            _ if index == selector_start && byte.is_ascii_whitespace() => selector_start += 1,
            _ => {}
        }
    }
    None
}
