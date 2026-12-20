# Lexicon — the words of everyday work, Thai and English

`jotjam` ships this list so that a search finds a note however it was worded: in Thai or English, the technical
term or the everyday one, a loanword in any of the ways people spell it. It is the program's data, not any
organisation's: a shelf's own words go in that shelf's `glossary.md`, which also adds to and overrides this list
(`a != b` there stops a pair here). `JOTJAM_LEXICON=off` leaves the list out; `JOTJAM_LEXICON=<file>` uses another file in
the same form.

One meaning a line, its words joined by `=`. Keep a line to one meaning: a word on two lines joins them. A word
that also means something else in daily speech (โปรด, ตาราง, งาน, ได้) stays out.

## Software and delivery

- bug = bugs = บั๊ก = บัก = defect
- bug fix = bugfix = แก้บั๊ก = ฟิกซ์บั๊ก
- hotfix = hot fix = ฮอตฟิกซ์ = ฮอตฟิก
- deploy = deployment = ดีพลอย = ดีพลอยด์ = ขึ้นโปรด = ขึ้นระบบ
- release = รีลีส = ปล่อยเวอร์ชัน
- go live = go-live = golive = โกไลฟ์ = ขึ้นระบบจริง
- rollback = roll back = โรลแบ็ก = โรลแบค = ย้อนเวอร์ชัน
- production = prod = โปรดักชัน = โปรดักชั่น
- staging = สเตจจิ้ง = สเตจจิง
- environment = env = เอนไวรอนเมนต์ = สภาพแวดล้อม
- uat = user acceptance test = ยูเอที
- repository = repo = รีโป = รีโพ
- pull request = merge request = รีเควสต์เมิร์จ = พีอาร์ = เอ็มอาร์
- merge = เมิร์จ = เมิร์ช
- commit = คอมมิต = คอมมิท
- code review = รีวิวโค้ด
- source code = code = โค้ด = ซอร์สโค้ด
- test = testing = เทส = เทสต์ = ทดสอบ
- unit test = ยูนิตเทส = ยูนิตเทสต์
- specification = spec = สเปก = สเปค
- requirement = requirements = รีไควร์เมนต์ = ข้อกำหนด
- feature = ฟีเจอร์ = ฟีเจอร์ใหม่
- function = ฟังก์ชัน = ฟังก์ชั่น
- configuration = config = คอนฟิก = คอนฟิค = การตั้งค่า
- update = อัปเดต = อัพเดต = อัพเดท = อัปเดท
- upgrade = อัปเกรด = อัพเกรด
- install = installation = ติดตั้ง = อินสตอล
- version = เวอร์ชัน = เวอร์ชั่น
- patch = แพตช์ = แพทช์
- script = สคริปต์ = สคริปท์
- pipeline = ไปป์ไลน์ = ไพป์ไลน์
- sprint = สปรินต์ = สปริ้นท์
- backlog = แบ็กล็อก = แบ็คล็อก
- estimate = เอสติเมต = ประเมินเวลา
- workaround = เวิร์กอะราวด์ = ทางแก้ชั่วคราว
- root cause = รูทคอส = ต้นเหตุ
- software = ซอฟต์แวร์ = ซอฟท์แวร์
- program = โปรแกรม
- computer = pc = คอมพิวเตอร์ = คอม
- variable = ตัวแปร
- parameter = param = พารามิเตอร์
- default = ดีฟอลต์ = ค่าเริ่มต้น = ค่าตั้งต้น
- duplicate = ข้อมูลซ้ำ = ดูพลิเคต

## Systems and operations

- database = db = ดาต้าเบส = ฐานข้อมูล
- query = คิวรี = คิวรี่ = เควียรี
- server = เซิร์ฟเวอร์ = เซิฟเวอร์ = เซอร์เวอร์
- service = เซอร์วิส = เซอร์วิซ
- microservice = micro service = ไมโครเซอร์วิส
- api = เอพีไอ
- call api = ยิง api = ยิงเอพีไอ = เรียก api
- endpoint = end point = เอนด์พอยต์ = เอ็นพอยต์
- request = รีเควสต์ = รีเควส = คำขอ
- response = เรสปอนส์ = การตอบกลับ
- payload = เพย์โหลด
- integration = อินทิเกรต = อินทิเกรชัน = เชื่อมระบบ
- interface = อินเทอร์เฟซ = อินเตอร์เฟส
- log = logs = ล็อก = บันทึกการทำงาน
- lock = ล็อค = ติดล็อค
- cache = แคช = แคช์
- queue = คิว
- message queue = mq = เมสเสจคิว
- batch = แบตช์ = แบทช์
- cron = cron job = ครอน = ครอนจ็อบ
- schedule = ตารางเวลา = กำหนดการ = สเกดูล
- cloud = คลาวด์
- container = คอนเทนเนอร์
- kubernetes = k8s = คูเบอร์เนทีส = คูเบอเนทีส : the container orchestrator
- infrastructure = infra = อินฟรา = โครงสร้างพื้นฐาน
- load balancer = lb = โหลดบาลานซ์ = โหลดบาลานเซอร์
- firewall = ไฟร์วอลล์ = ไฟร์วอล
- vpn = วีพีเอ็น
- domain = โดเมน
- dns = ดีเอ็นเอส
- certificate = cert = ใบรับรอง = เซิร์ต
- encryption = encrypt = เข้ารหัส
- security = ซีเคียวริตี้ = ความปลอดภัย
- vulnerability = ช่องโหว่
- performance = เพอร์ฟอร์แมนซ์ = ประสิทธิภาพ
- memory = ram = แรม = หน่วยความจำ
- cpu = ซีพียู
- disk = ดิสก์
- disk full = ดิสก์เต็ม = พื้นที่เต็ม
- backup = แบ็กอัป = แบ็คอัพ = สำรองข้อมูล
- restore = รีสโตร์ = กู้คืน
- migration = migrate = ไมเกรต = ไมเกรท = ย้ายระบบ
- monitoring = monitor = มอนิเตอร์ = เฝ้าระวังระบบ
- alert = alarm = อะเลิร์ต = อลาร์ม
- notification = noti = แจ้งเตือน = โนติ
- incident = อินซิเดนต์ = เหตุขัดข้อง
- maintenance = เมนเทนแนนซ์ = ปิดปรับปรุง
- downtime = ดาวน์ไทม์
- on-call = on call = ออนคอล = อยู่เวร
- restart = reboot = รีสตาร์ท = รีสตาร์ต = รีบูต = รีบูท
- refresh = รีเฟรช = รีเฟรซ
- sync = synchronize = ซิงค์ = ซิงก์
- upload = อัปโหลด = อัพโหลด
- download = ดาวน์โหลด
- file = ไฟล์
- folder = directory = โฟลเดอร์ = ไดเรกทอรี
- spam = สแปม
- phishing = ฟิชชิง = ฟิชชิ่ง

## When something goes wrong (what people say)

- outage = down = system down = ล่ม = ระบบล่ม = เว็บล่ม = ดาวน์
- hang = hung = freeze = froze = stuck = ค้าง = แฮงค์ = แฮง = ระบบค้าง
- crash = แครช = เด้ง = แอปเด้ง
- broken = พัง = ระบบพัง
- slow = ช้า = อืด = หน่วง = ระบบช้า
- latency = response time = เวลาตอบสนอง
- error = เออเร่อ = เออเรอร์ = เออร์เรอร์ = ข้อผิดพลาด
- exception = เอ็กเซปชัน
- timeout = time out = ไทม์เอาต์ = ไทม์เอาท์ = หมดเวลา
- disconnect = connection lost = เน็ตหลุด = ขาดการเชื่อมต่อ
- delay = ดีเลย์ = ล่าช้า
- escalate = escalation = เอสคาเลต = เอสคาเลท

## People, apps and screens

- user = ผู้ใช้ = ผู้ใช้งาน = ยูสเซอร์ = ยูเซอร์
- account = user account = แอคเคานต์ = บัญชีผู้ใช้
- admin = administrator = แอดมิน = ผู้ดูแลระบบ
- login = log in = sign in = ล็อกอิน = ล็อคอิน = เข้าสู่ระบบ
- logout = log out = sign out = ล็อกเอาต์ = ออกจากระบบ
- password = รหัสผ่าน = พาสเวิร์ด
- permission = access right = สิทธิ์ = สิทธิ์การเข้าถึง
- authentication = auth = ยืนยันตัวตน
- token = โทเคน = โทเค็น
- app = application = แอป = แอพ = แอปพลิเคชัน = แอปพลิเคชั่น = แอพพลิเคชั่น
- website = web = เว็บ = เว็บไซต์ = เวบ
- internet = เน็ต = อินเทอร์เน็ต = อินเตอร์เน็ต
- network = เน็ตเวิร์ก = เครือข่าย
- mobile = มือถือ = โมบาย
- browser = เบราว์เซอร์ = บราวเซอร์
- email = e-mail = อีเมล = อีเมล์ = เมล = เมล์
- chat = แชท = แชต
- screen = หน้าจอ = สกรีน
- button = ปุ่ม
- frontend = front end = front-end = ฟรอนต์เอนด์ = หน้าบ้าน
- backend = back end = back-end = แบ็กเอนด์ = แบ็คเอนด์ = หลังบ้าน
- ui = user interface = ยูไอ
- ux = user experience = ยูเอ็กซ์
- dashboard = แดชบอร์ด
- report = รีพอร์ต = รายงาน
- document = documentation = docs = เอกสาร = ด็อก = ด็อค
- template = เทมเพลต = เทมเพลท = แม่แบบ
- print = ปริ้น = ปริ๊น = ปริ้นท์ = สั่งพิมพ์
- save = เซฟ
- check = เช็ค = เช็ก = ตรวจสอบ

## Work and tickets

- ticket = ทิกเก็ต = ทิกเกต = เคส
- issue = อิชชู่ = อิชชู = อิสชู่
- close ticket = resolved = ปิดเคส = ปิดงาน
- follow up = follow-up = ฟอลโลว์อัพ = ตามงาน = ติดตามงาน
- assign = แอสไซน์ = มอบหมายงาน
- priority = ไพรออริตี้ = พรีออริตี้ = ลำดับความสำคัญ
- urgent = asap = as soon as possible = ด่วน = เร่งด่วน
- fyi = for your information = แจ้งเพื่อทราบ
- deadline = เดดไลน์ = กำหนดส่ง
- meeting = ประชุม = มีตติ้ง = มีทติ้ง
- approve = approval = อนุมัติ = แอปพรูฟ = แอพพรูฟ
- confirm = คอนเฟิร์ม = ยืนยัน
- cancel = แคนเซิล = ยกเลิก
- presentation = present = พรีเซนต์ = พรีเซน = นำเสนอ
- outsource = เอาท์ซอร์ส = เอาต์ซอร์ส = จ้างภายนอก
- overtime = ot = โอที = ทำงานล่วงเวลา
- work from home = wfh = ทำงานที่บ้าน
- leave = day off = ลางาน = วันลา
- employee = staff = พนักงาน
- manager = ผู้จัดการ = เมเนเจอร์ = ผจก
- department = แผนก = ดีพาร์ทเมนต์
- headquarters = hq = สำนักงานใหญ่

## Trade and money

- order = ออร์เดอร์ = ออเดอร์ = คำสั่งซื้อ
- purchase order = po = ใบสั่งซื้อ
- invoice = ใบแจ้งหนี้ = อินวอยซ์ = อินวอย
- receipt = ใบเสร็จ = ใบเสร็จรับเงิน
- tax invoice = ใบกำกับภาษี
- quotation = quote = ใบเสนอราคา = โควเทชัน
- payment = เพย์เมนต์ = ชำระเงิน = การชำระเงิน = จ่ายเงิน
- refund = รีฟันด์ = คืนเงิน
- price = pricing = ราคา
- discount = ส่วนลด = ดิสเคาท์ = ดิสเคานต์
- promotion = promo = โปรโมชัน = โปรโมชั่น
- coupon = voucher = คูปอง = บัตรกำนัล = โค้ดส่วนลด
- customer = client = ลูกค้า
- supplier = vendor = ซัพพลายเออร์ = ผู้จัดจำหน่าย
- stock = inventory = สต็อก = สต๊อก = สต็อค = สินค้าคงคลัง
- warehouse = คลังสินค้า = โกดัง
- shipping = delivery = shipment = จัดส่ง = ส่งของ = ขนส่ง
- tracking number = เลขพัสดุ = เลขแทร็ก
- product = สินค้า = โปรดักต์
- sku = product code = รหัสสินค้า
- cutoff = cut-off = cut off = ตัดรอบ
- sla = service level agreement
- kpi = key performance indicator = ตัวชี้วัด
- budget = งบประมาณ = บัดเจ็ท
- cost = ต้นทุน = คอสต์
- expense = ค่าใช้จ่าย = คชจ
- revenue = รายได้
- profit = กำไร
- tax = ภาษี
- vat = value added tax = ภาษีมูลค่าเพิ่ม
- contract = คอนแทรกต์ = สัญญาจ้าง

## Everyday Thai

- อะไร = ไร
- บ้าง = มั่ง
- ไหม = มั้ย
- หรือเปล่า = ป่าว = รึเปล่า = รึป่าว
- หรือไม่ = รึไม่
- ได้ไหม = ได้มั้ย = ได้ป่าว = ได้หรือไม่
- อย่างไร = ยังไง
- ทำอย่างไร = ทำยังไง = ทำไง
- เท่าไร = เท่าไหร่
- เมื่อไร = เมื่อไหร่
- ทำไม = เหตุใด

## Property, stays and law

- tenant = ผู้เช่า = คนเช่า = ลูกบ้าน
- landlord = ผู้ให้เช่า = เจ้าของห้อง
- lease = สัญญาเช่า = หนังสือสัญญาเช่า
- property = ทรัพย์สิน = อสังหาริมทรัพย์ = อสังหา
- unit = ยูนิต = ห้อง = ห้องพัก
- room count = จำนวนห้อง
- move-in = move in = ย้ายเข้า = เข้าอยู่
- move-out = move out = ย้ายออก
- security deposit = เงินประกัน = เงินประกันความเสียหาย
- electricity rate = ค่าไฟ = ค่าไฟฟ้า
- water rate = ค่าน้ำ = ค่าน้ำประปา
- hotel = โรงแรม
- booking = reservation = จอง = การจอง
- check-in = check in = เช็กอิน = เช็คอิน
- check-out = check out = เช็กเอาต์ = เช็คเอาต์ = เช็กเอาท์ = เช็คเอาท์
- guest = แขก = ผู้เข้าพัก
- foreign guest = คนต่างชาติ = ชาวต่างชาติ = คนต่างด้าว
- permit = licence = license = ใบอนุญาต
- penalty = ค่าปรับ = โทษปรับ
- pet = สัตว์เลี้ยง
- pet hotel = โรงแรมสัตว์ = โรงแรมสัตว์เลี้ยง = โรงแรมหมาแมว
- pet boarding = รับฝากสัตว์เลี้ยง = รับฝากหมาแมว
- vaccine = vaccination = วัคซีน
- rabies = พิษสุนัขบ้า
- ocpb = สคบ = สำนักงานคณะกรรมการคุ้มครองผู้บริโภค
- tm30 = ตม.30 = ตม 30
- law = กฎหมาย = กม
- พระราชบัญญัติ = พ.ร.บ

## Agent work and UI

- review = รีวิว
- design = ดีไซน์ = ออกแบบ
- session = เซสชัน = เซสชั่น
- resume = รีซูม
- handoff = hand-off = ส่งต่องาน
- agent = เอเยนต์ = เอเจนต์
- plan = แผนงาน
- status = สถานะ = สเตตัส
- realtime = real-time = เรียลไทม์
- vector = vectors = เวกเตอร์
- limit = cap = เพดาน = ลิมิต
- warning = คำเตือน
- block = บล็อก = บล็อค
- step = steps = ขั้นตอน = สเต็ป = สเตป
- font = ฟอนต์ = ตัวหนังสือ = ตัวอักษร
- decision = คำตัดสิน = การตัดสินใจ
- criterion = criteria = เกณฑ์
- rule = rules = กฎ
- evidence = หลักฐาน

## Codes of any work

What a standard's or a tool's code is, so a note may use it without a glossary line of its own (`jotjam add` asks the
meaning of every code a note uses). `<n>` stands for the number: one line says what every such code is.

- UTF-<n> : a Unicode text encoding (UTF-8, UTF-16)
- UTF8 = UTF-8 : the Unicode text encoding most files and APIs use
- SHA-<n> : a secure hash algorithm of that many bits (SHA-1, SHA-256, SHA-512)
- SHA1 = SHA-1 : the 160-bit secure hash, no longer safe for signatures
- SHA256 = SHA-256 : the 256-bit secure hash
- SHA512 = SHA-512 : the 512-bit secure hash
- MD5 : a 128-bit hash, for checksums only, never for security
- AES-<n> : the AES cipher with a key of that many bits (AES-128, AES-256)
- AES256 = AES-256 : the AES cipher with a 256-bit key
- RSA-<n> : an RSA key of that many bits (RSA-2048)
- BASE64 : binary data written as 64 printable characters
- ISO-<n> : an ISO standard by its number (ISO-8601 dates, ISO-27001 security)
- ISO8601 = ISO-8601 : dates and times written as 2026-11-30T09:00:00Z
- ISO27001 = ISO-27001 : the information security management standard
- RFC-<n> : an IETF specification by its number
- CVE-<n> : a publicly listed security vulnerability, by year and number
- CWE-<n> : a class of software weakness, by number
- HTTP2 : version 2 of HTTP
- HTTP3 : version 3 of HTTP, over QUIC
- IPV4 : Internet Protocol version 4 (addresses like 10.0.0.1)
- IPV6 : Internet Protocol version 6
- OAUTH2 : the OAuth 2.0 authorisation framework
- X509 = X-509 : the standard format of TLS certificates
- E2E : end to end (a test or a flow through every part)
- B2B : business to business
- B2C : business to consumer
- P2P : peer to peer
- I18N : internationalisation
- L10N : localisation
- A11Y : accessibility
- EC2 : Amazon's virtual machines (Elastic Compute Cloud)
- P50 : the median of a measure (half of requests are faster)
- P95 : the value 95% of requests are under
- P99 : the value 99% of requests are under
- MP3 : an audio file format
- MP4 : a video file format
- H264 = H-264 : a video compression standard
