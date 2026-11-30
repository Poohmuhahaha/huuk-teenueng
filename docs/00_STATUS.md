# STATUS — content-planner-huuk (Huuk by teenueng)

- Category: Webapp | Priority: **P0-FLAGSHIP** (~90% แล้ว)
- Layout: `app/` = Vue 3 frontend, `server/` = Rust (Axum) backend (ย้ายจาก `apps/production`, `apps/server` 2026-09-27)
- Run: `bun run dev` (รูท) → backend `:8787` + frontend `:5173`
- Docs: `Docs/01_Dev` → `02_Design` → `03_Component` → `04_API` → `05_Tech-Stack` → `06_Business` (อ่านโค้ดจริง 2026-09-27)

## Pilot Readiness Gate (2026-11-13)

สรุปสถานะและคำสั่งที่ต้องรัน: `docs/PILOT_READINESS.md` · ขั้นตอน staging: `docs/STAGING_RUNBOOK.md`

- [x] ปิด public registration เป็นค่าเริ่มต้น (`ALLOW_REGISTRATION=false`) และ UI แสดง “Registration is currently closed”
- [x] G1 privilege escalation ผ่าน display name — register/profile rename ปฏิเสธชื่อใน staff directory + มี regression test
- [x] G2 paid plan self-upgrade — `set_plan` ให้เฉพาะ `users.manage` ตั้งแพ็กเกจเสียเงิน; frontend แสดง “ติดต่อทีมงาน”
- [x] G3 workspace data isolation — posts/ideas/hashtags/metrics/txns/content/campaigns ถูก scope ด้วย workspace
- [x] G4 member แก้/ลบ workspace — owner-only พร้อม regression test
- [x] G5 OAuth pick ข้าม workspace — pick ผูกกับ workspace และตรวจสิทธิ์ผู้เรียก
- [x] Pricing copy — ฟีเจอร์ที่ยังไม่มีติดป้าย `Planned` ไม่ขายเป็นฟีเจอร์ปัจจุบัน
- [x] Backup/restore drill — `ops/scripts/backup-drill.sh` + `deploy.sh verify-backup`
- [x] Rotate bootstrap token — `deploy.sh rotate-admin-token` (ต้อง reconnect platform หลัง rotate)
- [ ] Staging จริง + smoke test + rotate token (ต้องมี domain/credential)
- [ ] DPA / pilot agreement / VAT — ร่างแล้วใน `docs/legal/` ต้องให้นักกฎหมาย/นักบัญชีตรวจ
- [x] Review Hub MVP — magic link, comments, approve/request changes, expiry/revoke
- [ ] Video timecode proofing / visual diff / white-label PDF — ยังไม่สร้าง
- [x] Plan limits — workspace/member caps ตาม plan (manual activation, ไม่มี payment gateway)
- [x] Meta Facebook Page publishing — backend + Content Studio modal (ยังไม่มี Instagram/TikTok/YouTube)
- [ ] Real analytics และ social publishing เจ้าอื่น (Instagram/TikTok/YouTube) — ยังเป็น partial/mock
- [ ] `MAX_ACCOUNTS=20` — ต้องตัดสินใจว่าจะเพิ่มก่อนรับเอเจนซีหลายรายหรือไม่

## Next 3
1. Deploy staging + `deploy.sh smoke` + `deploy.sh rotate-admin-token` ก่อนเชื่อม OAuth
2. ต่อ OAuth จริง 1 เจ้า (Meta/Google/TikTok) end-to-end + ตรวจ `/#/profile?oauth`
3. เปิด backup systemd รายวัน + `deploy.sh verify-backup` และทดสอบ restore บน staging

## DoD
Client ล็อกอิน + สร้าง/ส่งบทความผ่าน `/#/studio` ได้บน `huuk.teenueng.com`
