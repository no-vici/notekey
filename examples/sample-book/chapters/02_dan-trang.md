# Dàn trang tiếng Việt

Để văn bản tiếng Việt hiển thị đẹp trên bản in, `book.sil` sử dụng:

- Khổ giấy **A5** với tỷ lệ lề vàng (`layout=division:12`, `offset=10mm`).
- Bộ font **Gentium Book Plus** làm chữ chính, kèm fallback **Libertinus Serif** và **JetBrainsMono Nerd Font** cho mã nguồn.
- Nhãn tự động tiếng Việt (*Chương*, *Phần*, *Phụ lục*, *Bảng*, *Hình*) được định nghĩa sẵn trong `book-styles.yml`.

```rust
fn main() {
    println!("Xin chào notekey!");
}
```
