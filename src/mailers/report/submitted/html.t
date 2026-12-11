<div style="font-family:Arial,sans-serif;max-width:560px;color:#1e1b3a">
    <h2 style="color:#4f46e5">Report baru</h2>
    <p><b>Dikirim oleh:</b> {{ sender | escape }}</p>
    <p><b>Nama pelapor:</b> {{ name | escape }}</p>
    <p><b>Email pelapor:</b> {{ email | escape }}</p>
    <p><b>Website:</b> {{ website | escape }}</p>
    <p><b>Fitur/Bug:</b> {{ title | escape }}</p>
    <p><b>Prioritas:</b> {{ priority | escape }}</p>
    <p><b>Deskripsi:</b></p>
    <p style="white-space:pre-line;background:#f4f4fb;padding:14px;border-radius:8px">{{ description | escape }}</p>
</div>
