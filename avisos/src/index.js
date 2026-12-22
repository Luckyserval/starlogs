// Recibe los errores y sugerencias de la app y los pasa a Discord, cada cosa a su canal.
// Las direcciones de los canales (WEBHOOK_ERRORES y WEBHOOK_SUGERENCIAS) son secretos de
// Cloudflare: no están aquí ni en la app.
// No guarda nada. Contesta siempre con una palabra: ok, limite, invalido o fallo.

const MAXIMO = 9 * 1024 * 1024;
const TEXTO = 3500;
const CAPTURAS = 3;
const TIPOS = {
  error: { titulo: "🐞 Error reportado", color: 0xe5484d, canal: "WEBHOOK_ERRORES" },
  sugerencia: { titulo: "💡 Sugerencia", color: 0xf5a524, canal: "WEBHOOK_SUGERENCIAS" },
};

const responder = (texto, status = 200) =>
  new Response(texto, { status, headers: { "content-type": "text/plain; charset=utf-8" } });

const corto = (v, n) => (typeof v === "string" ? v.trim().slice(0, n) : "");

/// Sólo PNG o JPEG de verdad, mirando cómo empieza el archivo.
function extension(b) {
  if (b[0] === 0x89 && b[1] === 0x50 && b[2] === 0x4e && b[3] === 0x47) return "png";
  if (b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff) return "jpg";
  return null;
}

/// El cuerpo entero, o null si pasa del máximo (aunque la cabecera diga otra cosa).
async function leer(req) {
  if (Number(req.headers.get("content-length") || 0) > MAXIMO || !req.body) return null;
  const partes = [];
  let total = 0;
  for await (const p of req.body) {
    total += p.length;
    if (total > MAXIMO) return null;
    partes.push(p);
  }
  return new Blob(partes);
}

export default {
  async fetch(req, env) {
    if (req.method !== "POST") return responder("Starlogs", 404);

    const ip = req.headers.get("cf-connecting-ip") || "?";
    if (!(await env.POR_PERSONA.limit({ key: ip })).success) return responder("limite");
    if (!(await env.EN_TOTAL.limit({ key: "todos" })).success) return responder("limite");

    let f;
    try {
      const cuerpo = await leer(req);
      if (!cuerpo) return responder("invalido");
      f = await new Response(cuerpo, { headers: { "content-type": req.headers.get("content-type") || "" } }).formData();
    } catch {
      return responder("invalido");
    }

    const tipo = Object.hasOwn(TIPOS, f.get("tipo")) ? TIPOS[f.get("tipo")] : null;
    const texto = corto(f.get("texto"), TEXTO);
    const capturas = f.getAll("captura");
    if (!tipo || !texto || capturas.length > CAPTURAS) return responder("invalido");

    const campos = [];
    const contacto = corto(f.get("contacto"), 100);
    if (contacto) campos.push({ name: "Contacto", value: contacto, inline: true });
    const equipo = [corto(f.get("version"), 20), corto(f.get("sistema"), 20)].filter(Boolean).join(" · ");
    if (equipo) campos.push({ name: "Versión", value: equipo, inline: true });

    const envio = new FormData();
    for (const [i, c] of capturas.entries()) {
      if (typeof c === "string") return responder("invalido");
      const datos = new Uint8Array(await c.arrayBuffer());
      const ext = extension(datos);
      if (!ext) return responder("invalido");
      envio.append(`files[${i}]`, new Blob([datos]), `captura-${i + 1}.${ext}`);
    }
    envio.append(
      "payload_json",
      JSON.stringify({
        username: "Starlogs",
        // Nadie puede avisar a @everyone ni a otras personas desde la app.
        allowed_mentions: { parse: [] },
        embeds: [{ title: tipo.titulo, description: texto, color: tipo.color, fields: campos, timestamp: new Date().toISOString() }],
      }),
    );

    try {
      const r = await fetch(env[tipo.canal], { method: "POST", body: envio });
      if (r.ok) return responder("ok");
      console.log("Discord contestó", r.status);
      return responder(r.status === 429 ? "limite" : "fallo");
    } catch {
      // El detalle del error podría traer la dirección del canal: no se registra.
      console.log("No se pudo llegar a Discord");
      return responder("fallo");
    }
  },
};
