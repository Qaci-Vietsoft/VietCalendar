"""Generates the account mockups (HTML) and screenshots them with headless Chrome."""
import os,subprocess
HEAD='<!doctype html><html lang="vi"><meta charset="utf-8"><title>VietCalendar</title><link rel="stylesheet" href="accounts.css">'
G,I,O,P,B,H='#0f6e5c','#4b55b8','#a8501f','#8e3f8c','#1d6a96','#c2410c'
EVS={2:[(G,'Chạy bộ')],9:[(I,'Họp nhóm')],13:[(G,'Ăn tối gia đình'),(O,'Sinh nhật Mai')],15:[(B,'Báo cáo tuần'),(P,'Minh · Họp')],17:[(I,'Demo sprint')],18:[(O,'Đón con')],22:[(B,'Duyệt kế hoạch'),(H,'Hoa · Nghỉ phép')],24:[(G,'Giáng sinh')]}
def grid(evs=True):
    cells=[];days=[30]+list(range(1,32))+[1,2,3]
    for i,d in enumerate(days):
        cur=0<i<=31
        t='<em class="today">%d</em><span class="lun">5/11 âm</span>'%d if (cur and d==13) else '<em style="color:%s">%d</em>'%('#1d1d1f' if cur else '#a1a1a6',d)
        e=''.join('<span class="ev" style="background:%s">%s</span>'%x for x in EVS.get(d,[])) if (evs and cur) else ''
        cells.append('<div>%s%s</div>'%(t,e))
    return '<div class="wk">'+''.join('<b>%s</b>'%x for x in 'T2 T3 T4 T5 T6 T7 CN'.split())+'</div><div class="grid">'+''.join(cells)+'</div>'
def row(color,name,on=True,hover=False):
    cb='<span class="cb" style="background:%s">✓</span>'%color if on else '<span class="cb off" style="border-color:%s"></span>'%color
    return '<div class="row%s">%s%s%s</div>'%(' hover' if hover else '',cb,name,'<span class="more">⋯</span>' if hover else '')
FECO='<div class="av">☺</div><div><b>Đăng nhập F-Eco</b><span>Kết nối VietMail, VietMeet và tổ chức</span></div>'
def sidebar(mine,others=None,plus=None):
    h='<aside><div class="cta">＋ Tạo sự kiện</div><div class="sec">Lịch của tôi<span class="plus%s">＋</span></div>'%(' on' if plus=='mine' else '')+''.join(mine)
    if others is not None:
        h+='<div class="sec">Lịch người khác<span class="plus%s">＋</span></div>'%(' on' if plus=='other' else '')+''.join(others)
    return h+'<div class="foot">'+FECO+'</div></aside>'
def page(name,side,overlay='',evs=True,note=None):
    main='<div class="card"><div class="tb"><h1>Tháng 12, 2026</h1><span>Hôm nay　‹　›</span></div>%s%s</div>'%(grid(evs),note or '')
    open(name+'.html','w').write(HEAD+'<header><strong><img src="../../../apps/desktop/assets/vietcalendar-icon.svg" alt="">VietCalendar</strong><div class="r"><span class="pill">Lưu trên thiết bị</span></div></header><main>%s<article>%s</article></main>%s</html>'%(side,main,overlay))
def acct(pv,color,email,open_=True,hover=False):
    return '<div class="acct%s"><span class="ch">%s</span><span class="pv" style="background:%s">%s</span><span class="em">%s</span><span class="more">⋯</span></div>'%(' hover' if hover else '','⌄' if open_ else '›',color,pv,email)
def crow(color,name,on=True,extra=''):
    cb='<span class="cb" style="background:%s">✓</span>'%color if on else '<span class="cb off" style="border-color:%s"></span>'%color
    return '<div class="row ind">%s%s%s</div>'%(cb,name,extra)
LOCK='<span class="lock">🔒</span>'
UNS='<span class="uns">chưa đồng bộ</span>'
GR,MS,AP='#4285f4','#0078d4','#555'
def groups(google_open=True,ms_open=True,hover=None,uns=False):
    h=row(G,'Cá nhân')
    h+=acct('G',GR,'linh@gmail.com',google_open,hover=='g')
    if google_open: h+=crow(I,'Linh Nguyễn' if not uns else 'Linh',extra=UNS if uns else '')+crow(O,'Gia đình')+crow(B,'Công việc')+crow('#0f766e','Dự án')+crow(P,'Ngày lễ ở Việt Nam',on=False,extra=LOCK)
    h+=acct('M',MS,'linh@congty.vn',ms_open,hover=='m')
    if ms_open: h+=crow('#c2410c','Lịch cơ quan')
    h+=acct('A',AP,'linh@icloud.com',False)
    h+=acct('↗','#9ca3af','Lịch .ics (chỉ đọc)',True)+crow('#8e3f8c','Lịch thi học kỳ',extra=LOCK)
    return [h]
mine=[row(G,'Cá nhân'),row(I,'Công việc'),row(O,'Gia đình'),row(B,'Lịch cơ quan')]
others=[row(P,'Minh Trần'),row(H,'Hoa Lê',on=False)]
page('empty',sidebar([row(G,'Cá nhân')]),evs=False,note='<div class="empty" style="position:absolute;left:560px;top:330px;background:#fff;width:520px;padding:20px;border-radius:12px;border:1px solid #e0e0e5">Chưa có sự kiện nào. Bấm <b>＋ Tạo sự kiện</b> để bắt đầu.<br>Lịch lưu ngay trên máy này, không cần đăng nhập.</div>')
page('add',sidebar([row(G,'Cá nhân')],plus='mine'),'<div class="scrim"></div><div class="pop" style="left:140px;top:190px;width:300px"><div class="it"><b>Google</b><small>Đăng nhập bằng Google</small></div><div class="it"><b>Microsoft (Outlook)</b><small>Đăng nhập bằng Microsoft</small></div><div class="it"><b>Apple (iCloud)</b><small>Lịch Apple của bạn</small></div><div class="it"><b>Khác</b><small>Dán liên kết lịch (.ics)</small></div></div>')
dlg=lambda t,body,ok,dis=False,back='Quay lại':'<div class="scrim"></div><div class="dlg"><h2>%s</h2>%s<div class="acts"><a>%s</a><span class="ok%s">%s</span></div></div>'%(t,body,back,' dis' if dis else '',ok)
SB=sidebar([row(G,'Cá nhân')])
bigbtn=lambda t,c:'<div style="margin-top:6px;border:1px solid #e0e0e5;border-radius:8px;height:48px;display:flex;align-items:center;justify-content:center;gap:10px;font-weight:700;color:#1d1d1f"><span style="font-size:20px;color:%s">●</span>%s</div>'%(c,t)
page('google',SB,'<div class="scrim"></div><div class="dlg"><h2>Thêm lịch Google</h2><p>Một cửa sổ trình duyệt sẽ mở để bạn chọn tài khoản Google. VietCalendar sẽ xem và <b>ghi</b> sự kiện vào lịch Google của bạn (hai chiều).</p>'+bigbtn('Đăng nhập bằng Google','#4285f4')+'<div class="acts"><a>Hủy</a></div></div>')
cal=lambda c,n,on=True:'<div class="row">%s%s</div>'%('<span class="cb" style="background:%s">✓</span>'%c if on else '<span class="cb off" style="border-color:%s"></span>'%c,n)
page('google-pick',SB,dlg('Chọn lịch Google','<p>Đã kết nối <b>linh@gmail.com</b>. Chọn các lịch muốn xem và đồng bộ hai chiều.</p>'+cal(I,'Linh Nguyễn')+cal(O,'Gia đình')+cal(B,'Công việc')+cal(P,'Ngày lễ ở Việt Nam')+'<div class="note">Chỉ đọc cho lịch không có quyền ghi · Tự cập nhật mỗi 15 phút.</div>','Xong'))
page('outlook',SB,'<div class="scrim"></div><div class="dlg"><h2>Thêm lịch Outlook</h2><p>Một cửa sổ trình duyệt sẽ mở để bạn đăng nhập tài khoản Microsoft (Outlook, Microsoft 365). VietCalendar sẽ xem và <b>ghi</b> sự kiện vào lịch của bạn (hai chiều).</p>'+bigbtn('Đăng nhập bằng Microsoft','#0078d4')+'<div class="acts"><a>Hủy</a></div></div>')
page('apple-mac',SB,dlg('Thêm lịch Apple','<p>Máy Mac đã có sẵn lịch iCloud của bạn. VietCalendar cần được phép <b>xem và sửa</b> lịch trên máy.</p><div class="note" style="margin-top:0">macOS sẽ hỏi quyền truy cập Lịch một lần.</div>'+cal(O,'Gia đình')+cal(I,'Cá nhân (iCloud)')+cal(B,'Du lịch'),'Cho phép và thêm'))
page('apple',SB,dlg('Thêm lịch Apple (iCloud)','<p>Apple không cho đăng nhập lịch bằng một nút. Cần một <b>mật khẩu riêng cho ứng dụng</b>, tạo mất khoảng 1 phút.</p><div style="border:1px solid #e0e0e5;border-radius:8px;height:44px;display:flex;align-items:center;justify-content:center;font-weight:700;color:#4338ca">Mở trang Apple để tạo mật khẩu ↗</div><label>Tài khoản Apple</label><div class="field">ten@icloud.com</div><label>Mật khẩu riêng cho ứng dụng</label><div class="field">xxxx-xxxx-xxxx-xxxx</div><div class="note">Hai chiều · Mật khẩu lưu trong kho khóa của hệ điều hành.</div>','Thêm lịch',True))
page('other',SB,dlg('Thêm lịch khác','<label>Dán liên kết lịch (.ics)</label><div class="field">https://</div><div class="note">Chỉ đọc 🔒 · Tự cập nhật mỗi 15 phút.</div>','Thêm lịch',True))
page('index',sidebar(groups(),others))
page('accounts-collapsed',sidebar(groups(google_open=False,ms_open=False),others))
page('account-menu',sidebar(groups(hover='g'),others),'<div class="pop flat" style="left:150px;top:150px;width:230px"><div class="it">Đồng bộ lại</div><div class="it">Chọn lịch…</div><hr><div class="it danger">Gỡ tài khoản</div></div>')
page('unsynced',sidebar(groups(uns=True),others),evs=True,note='<div style="position:absolute;right:40px;bottom:36px;width:360px;background:#fff;border:1px solid #f59e0b;border-radius:12px;padding:14px 16px;box-shadow:0 8px 24px rgba(0,0,0,.15)"><b style="color:#1d1d1f">Chưa đồng bộ lên Google</b><div style="color:#626267;margin:4px 0 10px">Họp nhóm được lưu trên máy. Không có kết nối tới Google. Sẽ tự thử lại.</div><span style="color:#4338ca;font-weight:700">Thử lại ngay</span></div>')
def opt(c,n,cur=False,dim=False):
    return '<div class="opt%s%s"><i class="dot" style="background:%s"></i>%s%s</div>'%(' cur' if cur else '',' dim' if dim else '',c,n,' 🔒' if dim else '')
page('event',sidebar(groups(),others),'<div class="scrim"></div><div class="dlg" style="width:520px"><h2>Sự kiện mới</h2><div class="field" style="color:#1d1d1f">Họp nhóm</div><label>Ngày giờ</label><div class="field" style="color:#1d1d1f">Thứ Hai 14/12/2026 · 09:00 – 10:00</div><label>Lịch</label><div class="sel"><span><i class="dot" style="background:%s"></i>&nbsp; Linh Nguyễn · linh@gmail.com</span><span>⌄</span></div><div class="pop" style="position:static;margin-top:6px;box-shadow:0 6px 18px rgba(0,0,0,.12)"><div class="grp">Thiết bị này</div>%s<div class="grp">linh@gmail.com</div>%s%s%s%s<div class="grp">linh@congty.vn</div>%s<div class="grp">Lịch .ics</div>%s</div></div>'%(I,opt(G,'Cá nhân'),opt(I,'Linh Nguyễn',cur=True),opt(O,'Gia đình'),opt(B,'Công việc'),opt(P,'Ngày lễ ở Việt Nam',dim=True),opt('#c2410c','Lịch cơ quan'),opt('#8e3f8c','Lịch thi học kỳ',dim=True)))
page('pick',SB,dlg('Chọn lịch','<p><b>linh@gmail.com</b> · chọn các lịch muốn xem và đồng bộ hai chiều.</p>'+cal(I,'Linh Nguyễn')+cal(O,'Gia đình')+cal(B,'Công việc')+cal('#0f766e','Dự án')+cal(P,'Ngày lễ ở Việt Nam <span style="color:#626267;font-size:12px">· chỉ đọc</span>',False)+'<div class="note">Sự kiện bạn tạo hoặc sửa ở các lịch ghi được sẽ được gửi lên Google.</div>','Xong'))
person=lambda n,s,x='':'<div class="ppl"><div class="av">%s</div><div><b style="color:#1d1d1f">%s</b><small>%s</small></div>%s</div>'%(''.join(w[0] for w in n.split()),n,s,x)
page('person',sidebar(mine,others,plus='other'),'<div class="scrim"></div><div class="dlg"><h2>Thêm lịch người khác</h2><p>Chỉ xem được lịch của người đã chia sẻ cho bạn hoặc người trong tổ chức.</p><div class="field" style="color:#1d1d1f">Mi</div>'+person('Minh Trần','Phòng Sản phẩm','<span class="pill">Đã thêm</span>')+person('Mai Anh','Đã chia sẻ lịch cho bạn')+person('Minh Ngọc','Phòng Kinh doanh')+'<div class="note">Cần đăng nhập F-Eco để tìm người trong tổ chức.</div><div class="acts"><a>Đóng</a></div></div>')
page('menu',sidebar([row(G,'Cá nhân'),row(I,'Công việc',hover=True),row(O,'Gia đình'),row(B,'Lịch cơ quan')],others),'<div class="pop flat" style="left:170px;top:214px;width:230px"><div class="sw"><i style="background:%s"></i><i class="sel" style="background:%s"></i><i style="background:%s"></i><i style="background:%s"></i><i style="background:%s"></i></div><hr><div class="it">Đổi tên</div><div class="it">Đồng bộ lại</div><hr><div class="it danger">Gỡ lịch này</div></div>'%(G,I,O,B,P))
page('feco',sidebar(mine,others),dlg('Kết nối F-Eco','<p>Đăng nhập F-Eco để dùng VietMail, VietMeet và lịch của tổ chức: mời họp, tìm đồng nghiệp, đặt phòng. Lịch trên máy vẫn dùng bình thường nếu bạn không đăng nhập.</p><label>Máy chủ</label><div class="field" style="color:#1d1d1f">https://feco.example.vn</div>','Đăng nhập F-Eco'))
for n in 'index accounts-collapsed account-menu unsynced event pick empty add google google-pick outlook apple-mac apple other person menu feco'.split():
    subprocess.run(['google-chrome','--headless=new','--no-sandbox','--hide-scrollbars','--allow-file-access-from-files','--window-size=1280,800','--screenshot=%s.png'%n,'file://%s/%s.html'%(os.getcwd(),n)],check=True,capture_output=True)
