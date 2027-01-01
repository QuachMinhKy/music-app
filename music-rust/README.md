# Music CMD bằng Rust

Mở CMD và chạy hai lệnh sau.

```bat
cd /d D:\karaoke-cmd
Music.cmd
```

Chạy `Music.cmd --lyrics` nếu muốn mở thẳng chế độ chỉ hiện lời. Cả hai chế độ đều chạy ngay trong CMD. Trên CMD cổ điển, chương trình tự mở rộng và khóa cứng cửa sổ vừa khít giao diện **72 cột × 36 dòng** (giữ nguyên tỉ lệ khung 2:1 cân đối như ban đầu, hiển thị trọn trang bản nhạc nhiều tầng mà không có thanh cuộn thừa) rồi tự khôi phục kích thước cũ khi thoát. Nếu chạy trong trình quản lý tab chặn đổi kích thước cửa sổ, khung giao diện sẽ tự căn giữa cả chiều ngang lẫn chiều dọc, tối thiểu 30 cột × 11 dòng. Không cần cài Python hay Rust để phát nhạc.

## Sử dụng

1. Chọn **Bắt đầu phát** để mở bài gần nhất hoặc **Chọn bài hát** để duyệt thư viện:
   - **Tìm kiếm nhanh không dấu:** Gõ trực tiếp chữ cái/số ngay trong danh sách bài hát để lọc tức thì theo tên bài hoặc ca sĩ (nhấn `Esc` để xóa từ khóa).
   - **Lọc & Hàng đợi (Queue):** Nhấn `Tab` để chuyển giữa *Tất cả · ♥ Yêu thích · Hàng đợi*. Nhấn `F2` (hoặc nhấp vào cột `♥`) để thả tim; nhấn `F3` (hoặc nhấp chuột phải vào bài) để xếp vào hàng đợi phát tiếp theo.
   - **Thêm / Sửa / Xóa bài hát (có thanh tiến độ & thông báo):**
     - Chọn **`+ Thêm bài hát`** để chọn tệp nhạc (`MP3`, `FLAC`, `WAV`, `OGG`) và tệp lời tùy chọn (`.lrc`, `.json`).
     - Nhấn **`F4`** trên một bài để **Sửa bài hát** (đổi tệp nhạc hoặc đổi tệp lời `.lrc`/`.json`).
     - Nhấn **`F5`** hoặc **`Delete`** trên một bài để **Xóa bài hát** (có hộp thoại xác nhận).
     - Cả 3 thao tác đều chạy nền kèm **thanh tiến độ trực quan (%)** và thông báo hoàn tất; ở chế độ Kaggle sẽ đồng bộ trực tiếp lên phiên bản mới của Dataset rồi tự xóa cache tạm.
2. Trong **Hiệu ứng Lyric**, dùng `←` / `→` để lọc nhanh theo nhóm (*Tất cả · Neon & Cyber · Thiên nhiên · Điện ảnh · Theo nhạc*) và dùng `↑` / `↓` để **xem thử trực tiếp** trên ô sân khấu mini ngay trong menu. Menu **Viền** (18 kiểu, gồm cả *Đèn LED VU-Meter* và *Chớp Góc Sân Khấu*) và **Hạt nền** (12 kiểu) cũng đổi trực tiếp phía sau khi di chuyển con trỏ.
3. **Sóng nhạc đa tầng & Âm thanh Menu:** Dải sóng FFT cao 3 tầng (24 mức chi tiết) kèm **đỉnh rơi (Peak-Hold)**. Khi di chuyển, chọn mục hoặc quay lại trong menu sẽ có âm thanh phản hồi êm tai (có thể bật/tắt tại mục **Âm thanh Menu** trong Menu chính). Nhấn **M** để bật/tắt phản ứng theo nhạc (hoặc **A** để tự động phối bộ hiệu ứng mới mỗi khi qua bài).
4. **Âm lượng & Độ lệch lời:** Dùng phím `↑` / `↓` hoặc cuộn chuột để chỉnh âm lượng mượt mà, nhấn phím `[` và `]` để chỉnh lệch lời ±0,05 giây cho từng bài (lưu tự động vào `lyric-offsets.json`), và nhấn `?` (hoặc `F1`) để mở bảng phím tắt.
5. **Câu sắp hát & Khuôn nhạc giả lập tùy biến (`K` / `J` / `I` / `O`):**
   - Câu kế tiếp hiện mờ tinh tế phía dưới và sáng dần khi gần tới nhịp vào lời (bật/tắt bằng phím **E**).
   - Nhấn phím **K** để **bật/tắt** khuôn nhạc giả lập trực tiếp từ lời bài hát (`.lrc` / `.json`). Khi nhạc phát tới mốc thời gian nào, cả nốt nhạc lẫn chữ lời hát tương ứng đều sáng vàng, nảy lên ngay tức khắc rồi rơi xuống chậm rãi theo nhịp ngân.
   - Tùy biến trực tiếp trong **Menu chính** (có khung xem thử trực tiếp bằng `Enter` hoặc `←`/`→`) hoặc ngay khi đang phát nhạc bằng phím tắt:
     - **`J` (`Số khung nhạc`):** Chuyển `1 / 2 / 3 / 4 khung` hiển thị cùng lúc (tự thu gọn thông minh vừa khít mọi cỡ cửa sổ kể cả `52×26`).
     - **`I` (`Cỡ khung nhạc`):** Chuyển giữa `Lớn (5 dòng)` · `Nhỏ (3 dòng)` · `Siêu gọn (1 dòng)`.
     - **`O` (`Cỡ nốt nhạc`):** Chỉ dùng 4 ký tự `♩ ♪ ♫ ♬` với 4 mức độ hiển thị: `Nhỏ (nét mảnh)` · `Vừa (chuẩn)` · `Lớn (in đậm)` · `Kép 2 ô (♪♫ ♫♬)`.

| Phím tắt | Chức năng |
| --- | --- |
| `Enter`, `Esc` | Mở menu, chọn hoặc trở về |
| `Space` | Phát, tạm dừng |
| `←` `→` | Tua ±5 giây (hoặc đổi trực tiếp tùy chọn trong Menu chính / nhóm Hiệu ứng Lyric) |
| `↑` `↓`, cuộn chuột | Chỉnh âm lượng, di chuyển trong menu |
| `1` – `5` / `Shift+1..5` | Gọi nhanh / Lưu cài đặt hiện tại vào 5 Preset sân khấu |
| `P`, `N` | Bài trước, bài sau (ưu tiên phát Hàng đợi nếu có) |
| `S`, `R` | Trộn bài, lặp bài |
| `F`, `C` | Yêu thích `♥`, chép tên bài và ca sĩ |
| `M`, `A` | Bật/tắt hiệu ứng theo nhạc, bật/tắt Auto-Mix qua bài |
| `K`, `J`, `I`, `O` | Bật/tắt khuôn nhạc, đổi số khung (`1–4`), đổi cỡ dòng (`5/3/1`), đổi cỡ icon nốt (`4 mức`) |
| `E`, `L`, `Z` (`F6`) | Bật/tắt câu sắp hát, chỉ hiện lời, đổi cỡ khung **2:1** (`52×26` / `64×32` / `72×36` / `80×40` / `92×46`) |
| `[` `]` | Chỉnh độ lệch lời ±0,05 giây |
| `?`, `H`, `F1` | Mở / đóng bảng hướng dẫn phím tắt |
| `Q` | Thoát chương trình |

*(Tất cả phím tắt chữ cái đều hoạt động bình thường kể cả khi đang bật `Caps Lock`.)*

### Giao diện & Preset

Mở **Menu chính → Giao diện** để xem trước trực tiếp 8 bộ màu kèm bộ cân bằng âm thanh (EQ 3 dải): *Midnight, Sakura, Ocean, Vintage, Hacker Terminal, Synthwave, Minimal White, Retro CRT*, hoặc chọn **Tùy chỉnh** để dùng âm thanh gốc.

Khi đang phát nhạc, nhấn phím `1` đến `5` để chuyển tức thì giữa 5 Preset sân khấu (*1: Neon Sôi Động, 2: Lofi Mưa Đêm, 3: Cực Quang Đại Dương, 4: Đĩa Than Cổ Điển, 5: Điện Ảnh Tối Giản*), hoặc nhấn `Shift + 1..5` để lưu phong cách yêu thích riêng vào từng phím.

## Kiểm tra và biên dịch

Chạy từ PowerShell trong thư mục `music-rust`:

- `.\music.exe --check` đọc lời, thời lượng và giải mã mẫu đầu của từng bài.
- `.\music.exe --check-audio` thử bài đang chọn ở âm lượng 0, tạm dừng, tua tới giây 30 và đo phổ FFT.
- `.\build.ps1` định dạng mã nguồn, chạy toàn bộ kiểm thử, biên dịch bản release, kiểm tra thư viện và cập nhật `music.exe`.
