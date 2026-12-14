"""Render organization flows using the account mockups' month grid and Chrome settings."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parent
template = (root.parent / 'accounts/index.html').read_text().replace('href="accounts.css"', 'href="../accounts/accounts.css"')
start = template.index('<aside>')
end = template.index('</aside>') + len('</aside>')
sidebar = """<aside><div class="cta">＋ Tạo sự kiện</div><div class="sec">Lịch của tôi</div>
<div class="row"><span class="cb" style="background:#4254a8">✓</span>Lịch cơ quan</div>
<div class="note">Chia sẻ lịch…</div><div class="sec">Lịch người khác</div>
<div class="field" style="color:#4338ca">Tìm người / Họp với…</div>
<div class="row"><span class="cb" style="background:#8e3f8c">✓</span>Minh Trần</div>
<div class="row"><span class="cb" style="background:#637080">✓</span>An Lê · Chỉ xem bận</div>
<div class="note">＋ Thêm người</div><div class="foot">F-Eco · VietCalendar Demo</div></aside>"""
base = template[:start] + sidebar + template[end:]
base = base.replace('background:#c2410c">Hoa · Nghỉ phép', 'background:#626b79">Bận')
def render(name, content=''):
    overlay = '<div class="scrim"></div><div class="dlg">' + content + '</div>' if content else ''
    page = root / (name + '.html')
    page.write_text(base.replace('</html>', overlay + '</html>'))
    subprocess.run(['google-chrome', '--headless=new', '--no-sandbox', '--hide-scrollbars',
                    '--allow-file-access-from-files', '--window-size=1280,800',
                    '--screenshot=' + str(root / (name + '.png')), page.as_uri()], check=True)

render('overlay')
search = '<h2>Tìm người</h2><div class="field">Minh</div>'
for source, person in [('F-Eco · VietCalendar Demo', 'Minh Trần'), ('Google Workspace · demo.vn', 'Minh Anh'), ('Microsoft 365 · studio.vn', 'Minh Phạm')]:
    search += f'<label>{source}</label><div class="row"><b>{person}</b><span style="margin-left:auto;color:#4338ca">Thêm　 Họp với…</span></div>'
render('search', search)
render('meeting', """<h2>Họp với Minh Trần</h2><label>Khách mời</label><div class="field">Minh Trần　·　An Lê</div>
<label>Tìm giờ chung　·　Thứ Ba, 15/12</label><div class="note">Giờ Việt Nam　　　 09:00　　　10:00　　　11:00</div>
<div class="row">Minh Trần　 <span class="pill">09:00–10:00 · Bận</span></div>
<div class="row">An Lê　　　 <span class="pill" style="background:#e5e7eb;color:#475569">09:00–10:00 · Bận</span></div>
<label>Giờ họp</label><div class="field">10:00 – 10:30</div>
<label>Đặt phòng F-Eco</label><div class="field">Sen　·　Trống　⌄</div>
<div class="acts"><a>Hủy</a><span class="ok">Lưu và gửi lời mời</span></div>""")
