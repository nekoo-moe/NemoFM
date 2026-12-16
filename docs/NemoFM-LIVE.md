# NemoFM · Phiếu chuẩn bị TikTok LIVE Studio

**Chỉ xem trước. Chủ kênh tự bắt đầu buổi LIVE.**

## Thông tin buổi phát

**Tiêu đề**

NemoFM — Chill Music Radio | Yêu cầu nhạc theo ý bạn

**Tiêu đề ngắn nếu giới hạn ký tự**

NemoFM | Chill Radio · Yêu cầu nhạc

**Mô tả**

Thư giãn cùng NemoFM. Yêu cầu bài hát yêu thích, thưởng thức lời nhạc đồng bộ và cùng mọi người tận hưởng không gian âm nhạc.

**Hướng dẫn cho người xem**

Gõ `!play tên bài` hoặc `!request tên bài`. Theo dõi, chia sẻ LIVE và thả 200 tim để nhận một lượt thường miễn phí. Quà đủ 2 xu được một lượt ưu tiên, đủ 5 xu được một lượt hỏa tốc. Hệ thống tự chọn mức cao nhất và giữ phần dư trong buổi LIVE. Mỗi người được chờ một bài. Bài hát dài tối đa 6 phút. Gõ `!queue` để xem bài kế tiếp hoặc `!skip` để bình chọn chuyển bài. Cần 5 người khác nhau.

## Cài đặt đề xuất khi xem trước

1. Tạo cảnh NemoFM, chọn khung ngang 16∶9 và chế độ xem máy tính. Tắt camera, micrô và các nguồn không dùng. Chọn chủ đề âm nhạc nếu có.
2. Thêm một nguồn Link với địa chỉ `http://127.0.0.1:3791/overlay`. Dùng kích thước 1920 × 1080, căn giữa, vừa khung, không cắt hoặc kéo giãn. Nếu nguồn Link không hỗ trợ địa chỉ nội bộ, dùng cửa sổ trình duyệt riêng chỉ hiển thị lớp phủ ở chế độ toàn màn hình. Không chiếu màn hình điều khiển hoặc cửa sổ chứa khóa.
3. Chọn 30 FPS và H.264 phần cứng Intel Quick Sync nếu có. Bắt đầu thử ở 4500 kb/s cho 1080p nếu đường truyền đủ dư. Nếu máy quá tải hoặc khung hình bị rớt, dùng 1280 × 720, 30 FPS và 3000 kb/s. Đây là mức thử, chưa đo tốc độ tải lên.
4. Nguồn hình NemoFM không phát âm thanh. Thu nemofm.exe khi dùng nhạc cục bộ hoặc nemofm-nemo.exe khi phát YouTube Music. Nếu không có thu riêng ứng dụng, chỉ lấy một đầu ra loa, tránh phát âm báo khác. Tắt giám sát âm thanh lặp. Khi nghe thử, điều chỉnh để đỉnh khoảng −12 đến −6 dBFS. Kiểm tra đồng bộ bằng bản ghi cục bộ trước khi phát.
5. Trong [trang quản trị](http://127.0.0.1:3791/dashboard), chọn Audience, nhập đúng tên tài khoản TikTok không có @ rồi chọn Connect. Trình đọc chỉ nhận sự kiện và không thể bắt đầu buổi LIVE. Khi chưa có phòng, trình đọc thử kết nối lại. Kiểm tra trạng thái Connected khi chủ kênh đã tự mở LIVE.

## Phạm vi hoạt động

Các yêu cầu và phiếu bầu áp dụng cho thư viện cục bộ trong music/. Chế độ YouTube tạm dừng yêu cầu. Chỉ dùng bản ghi đã được phép phát. Phản hồi hiển thị trực tiếp trên lớp phủ, không gửi tin nhắn vào TikTok.

Mỗi cấp giữ thứ tự đến trước. Lượt hỏa tốc không ngắt bài đang phát. Lượt đã nhận không hoàn lại khi người xem hủy. Các giá trị chỉ biểu thị quyền yêu cầu nhạc trong buổi LIVE. Trình đọc không chính thức cần nhận được đúng sự kiện và bảng giá quà của phòng. Quà thiếu thông tin giá sẽ không được cộng. Dữ liệu lượt và chống trùng được giữ trong bộ nhớ theo phòng, mất khi khởi động lại NemoFM. Không khởi động lại giữa buổi.

Trong Audience, quản trị viên có thể chỉnh giới hạn, danh sách chặn và ID điều hành viên. Điều hành viên có thể yêu cầu một bài thường khi chưa đủ điều kiện. Giới hạn nội dung vẫn áp dụng. Nút Next của quản trị viên chuyển bài ngay.
