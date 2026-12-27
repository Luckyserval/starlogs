// Guarda por 3 días los personajes que se comparten con un enlace. Cloudflare los borra solo.
// POST /        el archivo .warriors; contesta el código, o una palabra: limite, invalido o fallo.
// GET  /código  el archivo, o 404 si venció.
// No guarda quién lo subió ni quién lo bajó.

const MAXIMO = 24 * 1024 * 1024;
const DURA = 3 * 24 * 60 * 60;
const PAGINA = "https://luckyserval.github.io";
const LARGO = 10;
const CODIGO = /^\/([a-z0-9]{10})$/;
// Sin letras que se confundan entre sí. Son 32: cada una sale con la misma probabilidad.
const LETRAS = "abcdefghjkmnpqrstuvwxyz023456789";

const CABECERAS = {
  "access-control-allow-origin": PAGINA,
  "x-content-type-options": "nosniff",
  "content-security-policy": "default-src 'none'; sandbox",
};

const responder = (texto, status = 200) =>
  new Response(texto, { status, headers: { ...CABECERAS, "content-type": "text/plain; charset=utf-8" } });

const nuevoCodigo = () => Array.from(crypto.getRandomValues(new Uint8Array(LARGO)), (b) => LETRAS[b % LETRAS.length]).join("");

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
  return new Uint8Array(await new Blob(partes).arrayBuffer());
}

/// Un personaje es un objeto JSON. Leerlo entero sería caro: se mira cómo empieza y cómo termina.
const sirve = (d) => d.length > 2 && d[0] === 0x7b && d[d.length - 1] === 0x7d;

export default {
  async fetch(req, env) {
    const ruta = new URL(req.url).pathname;

    if (req.method === "POST" && ruta === "/") {
      const ip = req.headers.get("cf-connecting-ip") || "?";
      if (!(await env.POR_PERSONA.limit({ key: ip })).success) return responder("limite");
      if (!(await env.EN_TOTAL.limit({ key: "todos" })).success) return responder("limite");
      try {
        const datos = await leer(req);
        if (!datos || !sirve(datos)) return responder("invalido");
        const codigo = nuevoCodigo();
        await env.PERSONAJES.put(codigo, datos, { expirationTtl: DURA, metadata: { tam: datos.length } });
        return responder(codigo);
      } catch {
        // Por ejemplo, si se llegó al máximo diario del plan gratuito.
        return responder("fallo");
      }
    }

    const m = CODIGO.exec(ruta);
    if (!m || (req.method !== "GET" && req.method !== "HEAD")) return responder("Starlogs", 404);
    const { value, metadata } = await env.PERSONAJES.getWithMetadata(m[1], { type: "stream" });
    if (!value) return responder("vencido", 404);
    const headers = { ...CABECERAS, "content-type": "application/octet-stream", "content-disposition": "attachment" };
    if (metadata?.tam) headers["content-length"] = String(metadata.tam);
    if (req.method === "HEAD") {
      await value.cancel();
      return new Response(null, { headers });
    }
    return new Response(value, { headers });
  },
};
