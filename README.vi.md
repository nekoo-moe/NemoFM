# NemoFM
[English](README.md) · **Tiếng Việt**

NemoFM là phần mềm phát nhạc theo yêu cầu trên TikTok LIVE dành cho Windows. Người xem chọn bài qua bình luận. Chủ kênh điều khiển nhạc trong trang quản lý riêng. Màn hình phát sóng hiển thị lời nhạc đồng bộ, ảnh bìa, thứ tự bài chờ và số lượt bỏ qua.

[Cài đặt](#install) · [TikTok LIVE Studio](#live) · [Cloudflare Tunnel](#tunnel) · [Lệnh yêu cầu nhạc](#commands) · [Xử lý sự cố](#help)

![NemoFM Studio trên máy điều khiển với khung xem trước 16:9 và thư viện nhạc](docs/screenshots/nemofm-local.png)

| Cách dùng | Máy chạy NemoFM | Nguồn hình |
|---|---|---|
| Một máy | Cùng máy với LIVE Studio | `http://127.0.0.1:3791/overlay` |
| Hai máy, thử nhanh | Máy điều khiển | [Đường dẫn tạm](#temporary) |
| Hai máy, phát thường xuyên | Máy điều khiển | [Tên miền riêng](#domain) |

<a id="install"></a>
## Cài đặt trên Windows x64

Dùng Windows có giao diện đồ họa và thiết bị phát âm thanh hoạt động. Cài [Git](https://git-scm.com/download/win), [Rust qua rustup](https://rustup.rs/) với bộ công cụ MSVC stable, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) gồm **Desktop development with C++** và Windows SDK, [CMake](https://cmake.org/download/) có trong `PATH`, [Node.js](https://nodejs.org/) từ 22.23 kèm npm và [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) để đăng nhập.

Mở cửa sổ PowerShell mới. Lần đầu chạy, tập lệnh sẽ tải các thư viện, biên dịch giao diện, trình phát NemoMusic và máy chủ NemoFM.

~~~powershell
git clone https://github.com/nekoo-moe/NemoFM.git
Set-Location NemoFM
.\scripts\build.ps1
.\target\release\nemofm.exe --paused
~~~

1. Mở liên kết quản lý riêng trong cửa sổ PowerShell. Hoặc mở [Dashboard](http://127.0.0.1:3791/dashboard) và nhập khóa trong tệp `station.token`. Mỗi lần khởi động thông thường sẽ tạo khóa mới.
2. Trong **Studio**, chọn thiết bị âm thanh và phát thử một bài có sẵn. Mở [màn hình phát sóng](http://127.0.0.1:3791/overlay) để kiểm tra thanh thời gian.
3. Giữ cửa sổ PowerShell mở. Nhấn `Ctrl+C` để dừng. Lần sau, chạy lại lệnh cuối hoặc nhấp đúp `Start-NemoFM.cmd` để tự phát nhạc khi mở.

> **Giữ kín khóa điều khiển.** Tránh chiếu cửa sổ lệnh hoặc Dashboard lên LIVE. Không đưa tệp khóa, cơ sở dữ liệu, cấu hình cá nhân hay dữ liệu đăng nhập lên GitHub.

### Chọn nhạc và hình nền

- **YouTube Music** — Chọn **Đăng nhập** để dùng thư viện [NemoMusic](https://github.com/nekoo-moe/NemoMusic). Tìm theo tên bài và ca sĩ, rồi chọn **Phát** hoặc **+ Hàng đợi**. Hai bài đầu hàng chờ được tải trước ở chế độ im lặng. **Đóng** sẽ xóa hàng chờ YouTube Music và quay về trình phát nhạc trên máy ở trạng thái tạm dừng.
- **Studio** — Chép tệp FLAC, WAV, MP3, Ogg Vorbis hoặc AAC/M4A tương thích vào `music/`, rồi chọn **Rescan**. Giữ ít nhất một bài phát được trên máy. Đặt ảnh bìa và lời nhạc cùng tên với bài, chẳng hạn `Ca sĩ - Tên bài.flac` và `Ca sĩ - Tên bài.lrc`.
- **Lyrics** — Chọn lời trên máy hoặc tìm qua Better Lyrics, AMLL và LRCLIB. Tìm trực tuyến có thể gửi thông tin bài hát cho nhà cung cấp. Chọn **Local only** để tắt. Tăng độ lệch theo chiều dương để lời hiện sớm hơn.
- **Broadcast** — Chọn ảnh, nhập video nền lặp không tiếng hoặc tìm trong [Sucrose Store](https://github.com/Taiizor/Store). Nếu trình duyệt không nhúng được nền, thử bản xem trước GIF. Với nền dạng ứng dụng, chỉ chia sẻ đúng cửa sổ Sucrose và giữ mục Broadcast mở.

Chỉ phát nhạc và hình ảnh bạn có quyền sử dụng trên sóng. Bộ lọc bản gốc dựa vào thông tin bài hát nên có thể bỏ sót bản phối bị đặt sai tên.

<a id="live"></a>
## Thiết lập TikTok LIVE Studio

![TikTok LIVE Studio trên máy thuê đang xem trước giao diện dọc](docs/screenshots/tiktok-live-studio.png)

1. Tạo cảnh. Chọn **Mobile view** để phát dọc hoặc cảnh ngang để phát màn hình rộng. Chọn **Add source → Link** và nhập địa chỉ màn hình phát sóng. Nếu dùng hai máy, hãy [thiết lập đường hầm](#tunnel) trước.
2. Đặt kích thước nguồn trình duyệt **1080 × 1920** cho khung dọc, **1920 × 1080** cho khung ngang hoặc **1280 × 720** để giảm tải. Bắt đầu với 30 FPS. Căn vừa cảnh và xem thử trên giao diện điện thoại. NemoFM tự đổi bố cục theo kích thước cửa sổ. Nếu nguồn Link không cho chỉnh kích thước, hãy mở trình duyệt riêng đúng tỉ lệ rồi dùng nguồn quay cửa sổ.
3. **Chỉ thu âm thanh một lần.** Nếu dùng một máy, thu âm thanh hệ thống hoặc thu riêng từng ứng dụng (`nemofm-nemo.exe` cho YouTube Music, `nemofm.exe` cho nhạc trên máy). Nếu dùng hai máy, chuyển tiếng từ máy điều khiển sang đầu vào máy phát bằng thiết bị âm thanh hoặc phần mềm truyền âm thanh qua mạng. Chọn đầu vào đó trong LIVE Studio và kiểm tra thanh âm lượng trước khi phát.
4. Bắt đầu LIVE trên TikTok. Ở máy điều khiển, mở **Dashboard → Audience**, nhập tên tài khoản TikTok **không có dấu @** và chọn **Connect**. Đợi **Connected** rồi nhờ người xem gửi `!play Mở Lời boum`. Kiểm tra tên người yêu cầu cạnh bài trong hàng chờ.

**ON AIR** cho biết nhạc đang phát trên máy. **Connected** cho biết đã kết nối với phòng TikTok. Bình luận gửi trước lúc kết nối sẽ không được đọc lại.

<a id="tunnel"></a>
## Dùng Cloudflare Tunnel trên hai máy

Chạy `cloudflared` trên **máy chạy NemoFM**. Trên máy thuê, `127.0.0.1` trỏ về chính máy thuê. Đường hầm truyền giao diện và dữ liệu cập nhật qua HTTPS và WebSocket, **không truyền tiếng nhạc**.

> Dashboard, API điều khiển và giao diện phát sóng dùng chung cổng 3791. Hãy bảo vệ toàn bộ tên miền phụ. Không mở cổng 3791 ra Internet, bỏ xác thực cho cả trang hoặc gắn khóa điều khiển vào đường dẫn phát sóng.

Tải [cloudflared cho Windows x64](https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe) về máy chạy NemoFM. Mở PowerShell riêng tại thư mục vừa tải và chạy các lệnh sau. Nếu dùng đường dẫn tạm, giữ cửa sổ này mở.

~~~powershell
.\cloudflared-windows-amd64.exe --version
Invoke-RestMethod http://127.0.0.1:3791/health
~~~

<a id="temporary"></a>
### A. Thử nhanh khi chưa có tên miền

Khi nhận được `ok`, thay địa chỉ mẫu bằng email của bạn. Dùng phiên bản hỗ trợ [giới hạn truy cập theo email](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/trycloudflare/). Nếu lệnh không nhận tùy chọn này, cập nhật cloudflared hoặc dùng cách B.

~~~powershell
.\cloudflared-windows-amd64.exe tunnel --url http://127.0.0.1:3791 --allowed-mail you@example.com
~~~

Thêm `/overlay` vào cuối địa chỉ được cấp, ví dụ `https://random-host.trycloudflare.com/overlay`. Xác thực trên máy phát LIVE. Địa chỉ sẽ thay đổi khi bạn khởi động lại đường hầm. Cách này chỉ phù hợp để thử nghiệm.

<a id="domain"></a>
### B. Đường dẫn cố định với tên miền trên Cloudflare

1. Chọn tên miền phụ, ví dụ `fm.example.com`. Trước khi đưa lên mạng, vào **Zero Trust → Access controls → Applications**. Tạo [ứng dụng tự lưu trữ trên Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/self-hosted-public-app/) cho toàn bộ tên miền phụ và chỉ cho phép email của người vận hành.
2. Vào [Cloudflare Dashboard](https://dash.cloudflare.com/), chọn **Networking → Tunnels → Create Tunnel**. Đặt tên `NemoFM`, chọn Windows x64 và làm theo [hướng dẫn cài đặt](https://developers.cloudflare.com/tunnel/get-started/) trên máy chạy NemoFM. Chạy lệnh cài dịch vụ được cấp bằng quyền quản trị. Giữ kín mã kết nối.
3. Khi trạng thái là **Healthy**, tạo tuyến cho tên miền phụ trên với loại dịch vụ **HTTP** và địa chỉ gốc **`127.0.0.1:3791`**. Để trống phần đường dẫn để `/ws`, mã giao diện, phông chữ và hình nền đều tải được.
4. Mở cửa sổ ẩn danh để kiểm tra `https://fm.example.com/overlay` yêu cầu đăng nhập. Sau khi xác thực, kiểm tra lời nhạc và thời gian có chạy. Nếu nguồn Link không hỗ trợ đăng nhập, dùng LIVE Studio quay cửa sổ trình duyệt đã xác thực.

<a id="commands"></a>
## Lệnh dành cho người xem

| Bình luận | Kết quả |
|---|---|
| `!play Mở Lời boum` | Tìm bản gốc phù hợp trên YouTube Music và thêm vào hàng chờ. |
| `!nhac Nguyễn Văn Mười` · `!request Feel It d4vd` | Hai cách khác để đặt bài. Thêm tên ca sĩ nếu có nhiều bài trùng tên. |
| `!now` | Xem bài đang phát. |
| `!queue` | Xem bài sắp phát. |
| `!remove` · `!huy` | Hủy yêu cầu đang tìm hoặc bài của bạn đang chờ. |
| `!skip` · `!boqua` | Thêm một lượt bỏ qua bài đang phát. |
| `!help` | Xem danh sách lệnh rút gọn. |

NemoFM hiển thị phản hồi trên màn hình phát sóng. Ứng dụng dùng thư viện không chính thức [TikTok LIVE Connector](https://github.com/zerodytrash/TikTok-Live-Connector) và không tự gửi bình luận vào phòng.

### Luật hàng chờ mặc định

- **Mỗi người chờ một bài**, hàng chờ tối đa 25 bài. Thời gian chờ mặc định giữa các yêu cầu là 15 giây. Mỗi bài phát tối đa 6 phút.
- **Theo dõi + chia sẻ + 200 tim** giúp bài của bạn tiến một vị trí, mỗi buổi LIVE một lần. Quà tặng tích đủ **10 xu đã xác nhận** đưa bài lên **#2**. Vị trí **#1 luôn được giữ**. Nếu bài đã ở #1 hoặc #2, lượt nâng hạng và xu được giữ lại.
- **Đủ 30 tin nhắn bỏ qua** thì chuyển bài. Một người có thể gửi nhiều lần. Nếu hệ thống nhận lại cùng một mã tin nhắn, chỉ tính một lần.
- Màn hình hiển thị bốn bài đầu. Nếu bài mới đặt hoặc vừa được nâng hạng nằm ngoài bốn vị trí đầu, hệ thống sẽ hiện thêm một dòng tạm thời kèm thứ hạng thực tế.

<a id="help"></a>
## Xử lý sự cố

| Hiện tượng | Cách kiểm tra |
|---|---|
| Không thấy bài yêu cầu | Kiểm tra **Audience → Connected**, tên kênh và hàng chờ YouTube Music. Gửi lệnh mới sau khi kết nối. Hàng chờ thư viện trên máy được hiển thị riêng. |
| Có hình nhưng mất tiếng | Kiểm tra đầu ra máy điều khiển, đầu vào máy thuê và thanh âm lượng LIVE Studio. Thử lại sau khi ngắt Remote Desktop. |
| Lời đứng yên | Kiểm tra bài có đang phát, phiên đăng nhập Cloudflare và kết nối WebSocket tới `/ws`. Tải lại nguồn Link. |
| Bài không tải được | Thử một bản gốc khác. Lần chạy đầu có thể cần tải yt-dlp. Một số bản thu giới hạn khu vực hoặc yêu cầu tài khoản. |

## Phát triển

Dừng bản đang chạy trước khi biên dịch lại. Chạy các lệnh kiểm tra sau từ thư mục gốc của dự án.

~~~powershell
cargo test --workspace
cargo test --manifest-path nemo-bridge/Cargo.toml --locked
npm.cmd test --prefix web
node --test web/events.test.mjs
~~~

Để chạy thử, dùng `.\scripts\start.ps1 -Simulate`, cổng `3792` và khóa trong `simulation.token`. Bản mô phỏng dùng cơ sở dữ liệu riêng, tắt kết nối TikTok thật nhưng dùng chung tệp nhạc và hình nền. Mỗi lần chỉ nên chạy một chế độ.

[Kiến trúc](docs/architecture.md) · [OBS](docs/obs.md) · [Kiểm thử](docs/verification.md) · [Nguồn lời nhạc](docs/provider-compatibility.md) · [Ghi công và giấy phép](THIRD_PARTY_NOTICES.md)

## Giấy phép

Mã nguồn NemoFM được phát hành theo [GNU General Public License phiên bản 3.0](LICENSE) (`GPL-3.0-only`). Mã nguồn, phông chữ, hình ảnh và âm nhạc của bên thứ ba giữ nguyên giấy phép tương ứng. Xem [thông tin ghi công](THIRD_PARTY_NOTICES.md).
