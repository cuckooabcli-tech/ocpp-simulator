//! WebSocket 握手期认证辅助。
//!
//! 浏览器 `WebSocket` API 不允许自定义请求头，所以网页版只能绕道自己的后端代理
//! 才能带上 `Authorization`；桌面版直连，可以在握手请求上直接加头。
//!
//! 现实里需要这一层的场景：SteVe 的 OCPP 端点可配 Basic Auth、运营商在 Nginx /
//! Caddy 前面加一层口令保护、企业内网网关要求先过认证再升级到 WebSocket。

/// 标准字母表 + `=` 填充的 base64 编码。
///
/// 只用于 `user:pass` 这类短 ASCII 串，不追求通用性，因此不引入额外依赖。
fn b64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let n = match chunk.len() {
            1 => (chunk[0] as u32) << 16,
            2 => ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8),
            _ => ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32),
        };
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// 生成 `Authorization` 头的值：`Basic base64(user:pass)`。
///
/// 用户名为空视为「不认证」，但仍按 OCPP 常见配置允许空用户名 + 密码的用法，
/// 所以这里不做空值判断，由调用方决定是否添加该头。
pub fn basic_auth_value(user: &str, pass: &str) -> String {
    format!("Basic {}", b64(&format!("{}:{}", user, pass)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc7617_reference_vector() {
        assert_eq!(basic_auth_value("Aladdin", "open sesame"), "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
    }

    #[test]
    fn padding_lengths() {
        // 1 / 2 / 3 字节三种情况分别产生 `==`、`=`、无填充
        assert_eq!(b64("a"), "YQ==");
        assert_eq!(b64("ab"), "YWI=");
        assert_eq!(b64("abc"), "YWJj");
    }
}
