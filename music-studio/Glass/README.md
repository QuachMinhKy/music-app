# Music Studio Glass

Mở Glass\music-glass.exe trong thư mục music-studio. Để quay lại, đóng Glass và chạy music-studio.exe trong thư mục cha. Có thể dùng tham số --lyrics.

Ký hiệu nhạc dùng [Bravura](https://github.com/steinbergmedia/bravura) và biểu tượng dùng [Lucide](https://github.com/lucide-icons/lucide). Xem các giấy phép trong assets.

## Điều khiển

- Trong Thư viện nhạc, gõ hoặc dán tên bài, ca sĩ có dấu hoặc không dấu. Dùng dấu × để xóa từ khóa, Tab để đổi giữa Tất cả, Yêu thích và Hàng đợi. F4 sửa bài, F5 mở xác nhận xóa.
- Khi tải hoặc gửi phiên bản Kaggle, đồng hồ hiển thị thời gian chờ. Esc dừng lượt truyền hiện tại. Mỗi chiều truyền có giới hạn 15 phút. Nếu đã gửi dữ liệu, hãy kiểm tra phiên bản trên Kaggle trước khi thử lại vì dừng ứng dụng không hoàn tác yêu cầu đã nhận.

- Chọn Thêm bài hát trong menu chính hoặc danh sách bài. Chọn MP3, FLAC, OGG hoặc WAV, sau đó chọn Có để chỉ định LRC/JSON, Không để tìm lời cùng tên, hoặc Hủy để dừng.
- Trong danh sách bài hát, nhấn [Sửa] trên dòng tương ứng hoặc chọn bài bằng ↑/↓ và nhấn F4. Chọn đổi tệp nhạc hoặc tệp lời. Phím Esc hủy thao tác.
- Ở khung dọc 9:16 có khuông nhạc, khoảng 60% phía trên dành cho tên bài, khuông và lời. Phần dưới có sóng nhạc, tua, âm lượng và nút phát. Chế độ chỉ lời vẫn dùng toàn màn hình.

- Trong F10, chọn Giao diện để xem bảng màu của 20 mẫu hoặc trở về Tùy chỉnh. 12 mẫu mới giữ âm thanh nguyên bản. Đổi giao diện không thay đổi font đã chọn.
- Chọn Font lời hát trong F10 để xem thử tiếng Việt trên nền giao diện và đổi chữ trên khuông nhạc hoặc ở chế độ Lời hát mượt. Chế độ cổ điển giữ font đơn cách. Studio tích hợp 22 font Google Fonts, kèm giấy phép OFL trong thư mục fonts của dự án.
- Độ cao nảy chữ và nốt nhận giá trị từ 0 đến 4×, ví dụ 2,75. Biên độ thực tế phụ thuộc vào khoảng trống của từng hàng.

- F10 mở và đóng thiết lập Studio. Escape đóng bảng. Khi bảng mở, phím điều khiển bài hát tạm ngưng để tránh thao tác nhầm.
- F7 chuyển qua lại giữa khung ngang 2:1 và khung dọc 9:16. Trong F10 → Tỉ lệ khung, chọn Gốc để trở về bố cục vuông cũ. Studio lưu tỉ lệ đã chọn và căn giữa sân khấu khi kéo cửa sổ.
- F6 hoặc Z đổi kích thước cửa sổ và giữ tỉ lệ đang chọn. Việc đổi khuông và nốt không gửi yêu cầu đổi kích thước cửa sổ.
- Chọn 4 khuông, 5 dòng và thử 4 cỡ nốt khi phát bài có lời. Cao độ được mô phỏng từ lời như bản cũ. Các từ nằm dưới nốt. Bật tắt khuông để chuyển giữa bản nhạc và lời toàn màn hình.
- Khi phát nhạc, nhấn K để chuyển giữa khuông nhạc và lời bài hát kiểu cũ. Khi K tắt khuông, Studio cũng tắt và lưu tùy chọn Lời hát mượt. Bạn có thể bật lại tùy chọn này trong F10.
- Chọn kiểu hạt trong menu hiệu ứng cũ. Tốc độ hạt áp dụng cho chuyển động, cỡ tuyết áp dụng cho tuyết cổ điển và bão tuyết. Chất lượng điều chỉnh số hạt và độ chi tiết của nền.
- Khi dùng giao diện, viền và sóng nhạc lấy màu chủ đạo của giao diện. F10 cho phép chọn kiểu viền, tốc độ 0,25–3× và độ đậm nhạt. Mức 0% giữ màu gốc, số âm làm đậm và số dương làm nhạt. Trong menu Hiệu ứng Viền, dùng ← → để chỉnh từng mục. Cả chế độ Tùy chỉnh và các giao diện có sẵn đều có bốn kiểu viền gồm Chớp giật, 2 ánh sáng đuổi, 3 ánh sáng đuổi và 4 ánh sáng đuổi. Dải sáng mờ dần đến trong suốt. Kiểu Nhịp nhạc cũ chuyển thành 2 ánh sáng đuổi.
- Khi tải bài chưa có sẵn trên máy, vòng sáng và thanh chuyển động cho biết Studio đang chờ dữ liệu. Các thao tác thêm, sửa và xóa bài vẫn hiện phần trăm tiến độ.
- FPS là mục tiêu yêu cầu vẽ lại. Tần số màn hình, VSync và GPU ảnh hưởng đến tốc độ thực tế.

## Dữ liệu

Glass đọc studio-config.json của Studio khi chưa có thiết lập riêng, sau đó lưu thay đổi vào studio-glass.json cạnh config.json. Hai bản dùng chung thư viện nhạc, favorites.txt và lyric-offsets.json. Thay đổi dữ liệu này ở một bản cũng áp dụng cho bản kia.

## Phát triển

Trong PowerShell chạy .\build.ps1 -Test để kiểm tra và .\build.ps1 để tạo bản phát hành. Script dùng bộ Rust và thư viện ngoại tuyến trong thư mục music-rust bên cạnh. File thực thi không cần bộ biên dịch. Giữ hai thư viện liên kết trong target/native nếu dọn bộ nhớ đệm Cargo.

Giao diện dùng eframe/egui với Glow. src/stage.rs vẽ nền, viền, lời và khuông theo tọa độ thực. src/main.rs xử lý cửa sổ, hạt và sóng. Menu, chân trang và chế độ chữ cổ điển vẫn dùng lưới nội bộ ở src/view.rs. Chưa có pipeline wgpu hay Bloom hậu kỳ.
