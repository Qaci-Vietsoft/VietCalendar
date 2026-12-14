"""Render organization flows using the account mockups' month grid and Chrome settings."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parent
template = (root.parent / 'accounts/index.html').read_text().replace('href="accounts.css"', 'href="../accounts/accounts.css"')
start = template.index('<aside>')
end = template.index('</aside>') + len('</aside>')
sidebar = """<aside><div class="cta">＋ Tạo sự kiện</div><div class="sec">Lịch của tôi</div>
<div class="row"><span class="cb" style="background:#4254a8">✓</span>Lịch cơ quan<span style="margin-left:auto">…</span></div>
<div class="sec">Lịch người khác</div>
<input aria-label="Tìm người" placeholder="Tìm người" class="field" style="width:100%;font:inherit">
<div class="row"><span class="cb" style="background:#8e3f8c">✓</span>Minh Trần</div>
<div class="row"><span class="cb" style="background:#637080">✓</span>An Lê · Chỉ xem bận</div>
<div class="foot">Tổ chức VietCalendar · VietCalendar Demo</div></aside>"""
base = template[:start] + sidebar + template[end:]
base = base.replace('background:#c2410c">Hoa · Nghỉ phép', 'background:#626b79">Bận')
def render(name, content='', layout=base):
    overlay = '<div class="scrim"></div><div class="dlg">' + content + '</div>' if content else ''
    page = root / (name + '.html')
    page.write_text(layout.replace('</html>', overlay + '</html>'))
    subprocess.run(['google-chrome', '--headless=new', '--no-sandbox', '--hide-scrollbars',
                    '--allow-file-access-from-files', '--window-size=1280,800',
                    '--screenshot=' + str(root / (name + '.png')), page.as_uri()], check=True)

menu = '<div class="pop flat" style="left:185px;top:214px;width:200px"><div class="it">Chia sẻ lịch…</div></div>'
render('overlay', layout=base.replace('</main>', '</main>' + menu))
results = '<section style="margin:3px 0;padding:8px 10px;background:white;border:1px solid #ddd;border-radius:8px">'
for source, person in [('Tổ chức VietCalendar', 'Minh Nguyễn'), ('Google Workspace', 'Minh Anh'), ('Microsoft 365', 'Minh Phạm')]:
    results += f'<div style="font-size:12px;color:#626267;margin-bottom:2px">{source}</div><strong>{person}</strong><div style="color:#4338ca;font-size:13px;margin:4px 0 10px">Thêm　　 Họp với…</div>'
search_layout = base.replace('placeholder="Tìm người"', 'value="Minh" placeholder="Tìm người"')
render('search', layout=search_layout.replace('font:inherit">', 'font:inherit">' + results + '</section>'))
render('meeting', """<h2>Họp với Minh Trần</h2><label>Khách mời</label><div class="field">Minh Trần　·　An Lê</div>
<label>Tìm giờ chung　·　Thứ Ba, 15/12</label><div class="note">Giờ Việt Nam　　　 09:00　　　10:00　　　11:00</div>
<div class="row">Minh Trần　 <span class="pill">09:00–10:00 · Bận</span></div>
<div class="row">An Lê　　　 <span class="pill" style="background:#e5e7eb;color:#475569">09:00–10:00 · Bận</span></div>
<label>Giờ họp</label><div class="field">10:00 – 10:30</div>
<label>Đặt phòng · Tổ chức VietCalendar</label><div class="field">Sen　·　Trống　⌄</div>
<div class="acts"><a>Hủy</a><span class="ok">Lưu và gửi lời mời</span></div>""")
