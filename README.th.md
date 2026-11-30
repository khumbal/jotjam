# jotjam — คลังความรู้ที่ AI agent อ่าน อ้างอิง และเขียนเพิ่มได้

[English](README.md) · **ภาษาไทย**

`jotjam` เปลี่ยนโฟลเดอร์ของ note แบบ markdown ธรรมดาให้เป็นความจำที่ agent ใช้ได้จริง: หาเนื้อหาที่ตอบคำถาม
ส่งให้พร้อม**อ้างอิงถึงหัวข้อและบรรทัด** บอกตรง ๆ ว่า**เรื่องไหนคลังไม่รู้** และให้ agent **เขียนสิ่งที่เรียนรู้กลับ**
โดยไม่แก้ของเดิมแม้แต่ตัวอักษรเดียว

- **Note เป็นของคุณ** เป็นไฟล์ markdown ใน git repo ของคุณเอง (เรียกว่า "shelf") ไม่มี server ไม่มีบัญชี
  ดัชนีค้นหาเป็นแค่ cache ในเครื่องที่สร้างใหม่จากไฟล์ได้เสมอ
- **ออกแบบมาสำหรับ context ของ model** กำหนดงบ token ได้ ได้เนื้อหาที่ตอบดีที่สุดก่อน แต่ละท่อนอ้างอิงเป็น
  `shelf:path§n` พร้อมเลขบรรทัด อายุของ note ใครเป็นเจ้าของเรื่อง และต้องแก้ที่ไหน
- **รู้ตัวว่าไม่รู้** ถ้า note แค่เฉียดคำถาม คำตอบจะบอกเอง (`<coverage weak="yes">`) พร้อมบอกว่าควรถามใคร
  แทนที่จะส่งคำตอบมั่วที่ดูมั่นใจ
- **ให้ agent เขียนได้อย่างปลอดภัย** `jotjam add` เพิ่มได้แค่หัวข้อใหม่ที่ลงวันที่และแหล่งที่มา แล้ว commit ให้
  ข้อความที่ดูเหมือน secret จะถูกปฏิเสธ ไม่มีการแก้ ย้าย หรือลบของเดิม
- **ไทยและอังกฤษ ทั้งศัพท์เทคนิคและคำที่คนพูดจริง** มีพจนานุกรมคำทำงานมาให้ เพิ่มคำของทีมและโปรเจกต์ได้
  และเรียนรู้คู่คำจาก note เอง: ค้น `เว็บค้าง` เจอ "the service hung"
- **โปรแกรมเดียว ขนาดเล็ก** เขียนด้วย Rust ใช้ SQLite FTS5 ในตัว สร้างดัชนี 200,000 note ครั้งแรกใน 34 วินาที
  และอัปเดตหลังมีไฟล์เปลี่ยนใน 26 มิลลิวินาที

## ติดตั้ง

**Claude Code** — plugin เดียวได้ครบ: เครื่องมือ MCP, hook ที่นึก note ขึ้นมาเองเมื่อ prompt เอ่ยถึงเรื่องนั้น,
skill ที่บอกว่าเมื่อไหร่ควรอ่านและเขียน และ subagent `librarian`

```
/plugin marketplace add khumbal/jotjam
/plugin install jotjam@jotjam
```

ครั้งแรกที่ต้องใช้ plugin จะดาวน์โหลดโปรแกรมของเครื่องนั้นจาก release ของโปรเจกต์เอง (ตรวจ checksum ด้วย)
ถ้าติดตั้งไว้แล้วหรือมีใน `PATH` ก็ใช้ตัวนั้น

**เครื่องไหนก็ได้** (Linux, macOS) — โปรแกรมเดียวใน `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/khumbal/jotjam/main/install.sh | sh
```

**ด้วย cargo** (จาก [crates.io](https://crates.io/crates/jotjam)) หรือ build เอง:

```bash
cargo install jotjam --locked
git clone https://github.com/khumbal/jotjam && cd jotjam && cargo build --release
```

Windows ยังไม่รองรับโดยตรง ใช้ผ่าน WSL

## เริ่มใช้

```bash
jotjam init general ~/notes/general        # shelf หนึ่งอัน: git repo ว่างสำหรับ note
jotjam init acme ~/notes/acme              # แยก shelf ตามองค์กร ความรู้และสิทธิ์เข้าถึงไม่ปนกัน

jotjam add acme:systems/orders/orders-api --source "ฉันเอง 2026-11-30" <<'NOTE'
---
title: orders api
aliases: [order service, ระบบออร์เดอร์]
owner: ทีม orders
---
รับคำสั่งซื้อจากเว็บและแอป แล้วเรียก [[payment api]] ตัดเงิน ถ้าตัดเงินไม่ผ่านจะลองใหม่ 3 ครั้ง
NOTE

jotjam find "ระบบออร์เดอร์ ลองใหม่กี่ครั้ง"       # note ที่ตรงที่สุดก่อน
jotjam context "ทำไมลูกค้าโดนตัดเงินซ้ำ"          # สิ่งที่ agent อ่าน
```

เปิด shelf ด้วยโปรแกรมแก้ markdown ตัวไหนก็ได้ รวมถึง Obsidian

## ให้ agent ใช้

| agent | วิธี |
|---|---|
| Claude Code | plugin ข้างบน หรือ `claude mcp add jotjam -- jotjam mcp` |
| client ที่รองรับ MCP | server แบบ stdio: คำสั่ง `jotjam` อาร์กิวเมนต์ `["mcp"]` |
| อะไรก็ตามที่มี shell | ใช้คำสั่งตรง ๆ และให้ [`AGENTS.md`](AGENTS.md) เป็นคำแนะนำ |

## เอกสาร

เอกสารฉบับเต็มเป็นภาษาอังกฤษ: [README.md](README.md) และโฟลเดอร์ [docs/](docs/)
กติกาของคลังอยู่ที่ [`library/librarian.md`](library/librarian.md) และ [`library/catalog.md`](library/catalog.md)

## สัญญาอนุญาต

[MIT](LICENSE) ข้อมูลคำไทยใน [`library/thai/`](library/thai/) มาจาก PyThaiNLP (CC0-1.0) และพจนานุกรมทับศัพท์
ไทย–อังกฤษของ Wannaphong Phatthiyaphaibun (CC-BY-4.0) ตามสัญญาอนุญาตของแต่ละชุด
