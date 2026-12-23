package com.luckyserval.wcsheetmaker;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.provider.Settings;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.ArrayList;

/**
 * Actividad de la app. La interfaz y la ficha las dibuja Rust (libwcsm.so); esta clase sólo
 * hace lo que necesita Java: el selector de archivos, Descargas, Compartir, el portapapeles y
 * la descarga e instalación de actualizaciones. Rust la llama por JNI.
 */
public class Principal extends NativeActivity {
    static {
        System.loadLibrary("wcsm");
    }

    private static final int ELEGIR = 4127;
    private static final int ELEGIR_FICHA = 4128;
    /** Tope por archivo elegido, para no quedarse sin memoria. */
    private static final int MAXIMO = 64 * 1024 * 1024;

    /** Respuesta del selector, implementada en Rust. Vacía si el usuario canceló. */
    private native void alElegir(byte[][] datos, String[] nombres);

    /** El personaje o la copia elegida, ya en un temporal. Null si se canceló, «!» si falló. */
    private native void alElegirFicha(String ruta);

    // ───────────── Enlaces de personajes ─────────────

    /** Enlace con el que se abrió la app, hasta que Rust lo pide. */
    private String enlace;

    /** Avisa a Rust que llegó un enlace con la app abierta. */
    private native void alLlegarEnlace();

    private boolean guardarEnlace(Intent i) {
        // Al volver desde «Recientes» Android repite el enlace viejo: ese no cuenta.
        if (i == null || !Intent.ACTION_VIEW.equals(i.getAction()) || i.getDataString() == null
                || (i.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) {
            return false;
        }
        synchronized (this) {
            enlace = i.getDataString();
        }
        return true;
    }

    @Override
    protected void onCreate(Bundle estado) {
        if (estado == null) {
            guardarEnlace(getIntent());
        }
        super.onCreate(estado);
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        if (guardarEnlace(i)) {
            alLlegarEnlace();
        }
    }

    public synchronized String tomarEnlace() {
        String e = enlace;
        enlace = null;
        return e;
    }

    // ───────────── Elegir archivos ─────────────

    public void elegir(final String mime, final boolean varias) {
        runOnUiThread(new Runnable() {
            public void run() {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(mime);
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, varias);
            try {
                startActivityForResult(i, ELEGIR);
            } catch (Exception e) {
                alElegir(new byte[0][], new String[0]);
            }
            }
        });
    }

    /** Elige un personaje o una copia con todos. */
    public void elegirFicha() {
        runOnUiThread(new Runnable() {
            public void run() {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            try {
                startActivityForResult(i, ELEGIR_FICHA);
            } catch (Exception e) {
                alElegirFicha("!");
            }
            }
        });
    }

    /** La copia puede ser grande: va a un archivo temporal, no a la memoria. */
    private void traerFicha(final Uri u) {
        new Thread(new Runnable() {
            public void run() {
            File f = new File(getCacheDir(), "importar.tmp");
            try (InputStream in = getContentResolver().openInputStream(u); OutputStream o = new FileOutputStream(f)) {
                pasar(in, o);
            } catch (Exception e) {
                f.delete();
                alElegirFicha("!");
                return;
            }
            alElegirFicha(f.getAbsolutePath());
            }
        }).start();
    }

    private static void pasar(InputStream in, OutputStream o) throws Exception {
        byte[] buf = new byte[65536];
        int n;
        while ((n = in.read(buf)) > 0) {
            o.write(buf, 0, n);
        }
    }

    @Override
    protected void onActivityResult(int pedido, int resultado, Intent datos) {
        super.onActivityResult(pedido, resultado, datos);
        if (pedido == ELEGIR_FICHA) {
            if (resultado == RESULT_OK && datos != null && datos.getData() != null) {
                traerFicha(datos.getData());
            } else {
                alElegirFicha(null);
            }
            return;
        }
        if (pedido != ELEGIR) {
            return;
        }
        final ArrayList<Uri> uris = new ArrayList<>();
        if (resultado == RESULT_OK && datos != null) {
            ClipData varios = datos.getClipData();
            if (varios != null) {
                for (int k = 0; k < varios.getItemCount(); k++) {
                    uris.add(varios.getItemAt(k).getUri());
                }
            } else if (datos.getData() != null) {
                uris.add(datos.getData());
            }
        }
        // Leer puede tardar (fotos grandes, archivos en la nube): fuera del hilo de la interfaz.
        new Thread(new Runnable() {
            public void run() {
            ArrayList<byte[]> bytes = new ArrayList<>();
            ArrayList<String> nombres = new ArrayList<>();
            for (Uri u : uris) {
                try (InputStream in = getContentResolver().openInputStream(u)) {
                    byte[] b = in == null ? null : leerTodo(in, MAXIMO);
                    if (b != null) {
                        bytes.add(b);
                        nombres.add(nombre(u));
                    }
                } catch (Exception e) {
                    // Se saltea el archivo que no se pudo leer.
                }
            }
            alElegir(bytes.toArray(new byte[0][]), nombres.toArray(new String[0]));
            }
        }).start();
    }

    private String nombre(Uri u) {
        try (Cursor c = getContentResolver().query(u, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) {
                return c.getString(0);
            }
        } catch (Exception e) {
            // Sin nombre: se usa el final de la dirección.
        }
        String n = u.getLastPathSegment();
        return n == null ? "archivo" : n;
    }

    private static byte[] leerTodo(InputStream in, int maximo) throws Exception {
        ByteArrayOutputStream sal = new ByteArrayOutputStream();
        byte[] buf = new byte[65536];
        int n;
        while ((n = in.read(buf)) > 0) {
            sal.write(buf, 0, n);
            if (sal.size() > maximo) {
                return null;
            }
        }
        return sal.toByteArray();
    }

    // ───────────── Guardar, compartir y copiar ─────────────

    /** Guarda en Descargas/Starlogs. Devuelve dónde quedó, o «!» y el motivo si falló. */
    public String guardarDescarga(String nombre, String mime, byte[] datos) {
        return aDescargas(nombre, mime, new ByteArrayInputStream(datos));
    }

    /** Lo mismo con un archivo que ya está escrito, sin cargarlo en memoria. */
    public String guardarArchivo(String nombre, String mime, String ruta) {
        try (InputStream in = new FileInputStream(ruta)) {
            return aDescargas(nombre, mime, in);
        } catch (Exception e) {
            return "!" + e.getMessage();
        }
    }

    private String aDescargas(String nombre, String mime, InputStream datos) {
        ContentResolver r = getContentResolver();
        Uri u = null;
        try {
            ContentValues v = new ContentValues();
            v.put(MediaStore.MediaColumns.DISPLAY_NAME, nombre);
            v.put(MediaStore.MediaColumns.MIME_TYPE, mime);
            v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Starlogs");
            v.put(MediaStore.MediaColumns.IS_PENDING, 1);
            u = r.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
            if (u == null) {
                return "!No se pudo crear el archivo en Descargas";
            }
            try (OutputStream o = r.openOutputStream(u)) {
                if (o == null) {
                    return "!No se pudo escribir en Descargas";
                }
                pasar(datos, o);
            }
            v.clear();
            v.put(MediaStore.MediaColumns.IS_PENDING, 0);
            r.update(u, v, null, null);
            // Si ya había uno con ese nombre, Android le agrega un número.
            String real = nombre;
            try (Cursor c = r.query(u, new String[] {MediaStore.MediaColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst() && !c.isNull(0)) {
                    real = c.getString(0);
                }
            }
            return "Descargas/Starlogs/" + real;
        } catch (Exception e) {
            // Sin espacio, por ejemplo: que no quede un archivo a medias.
            if (u != null) {
                r.delete(u, null, null);
            }
            return "!" + e.getMessage();
        }
    }

    /** Carpeta de archivos que se pueden compartir; la sirve el proveedor {@link Archivos}. */
    public String carpetaCompartir() {
        File d = new File(getCacheDir(), Archivos.CARPETA);
        d.mkdirs();
        return d.getAbsolutePath();
    }

    /** Abre «Compartir» con un archivo de la carpeta para compartir. */
    public String compartir(String ruta, String mime) {
        final Intent i = new Intent(Intent.ACTION_SEND);
        Uri u = Archivos.direccion(this, new File(ruta));
        i.setType(mime);
        i.putExtra(Intent.EXTRA_STREAM, u);
        i.setClipData(ClipData.newRawUri("", u));
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        runOnUiThread(new Runnable() { public void run() { startActivity(Intent.createChooser(i, "Compartir ficha")); } });
        return "";
    }

    public String copiarTexto(final String texto) {
        runOnUiThread(new Runnable() {
            public void run() {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("Starlogs", texto));
            }
            }
        });
        return "";
    }

    /** Texto copiado, o null si no hay. */
    public String leerTexto() {
        try {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            ClipData d = cm == null ? null : cm.getPrimaryClip();
            CharSequence t = d == null || d.getItemCount() == 0 ? null : d.getItemAt(0).getText();
            return t == null ? null : t.toString();
        } catch (Exception e) {
            return null;
        }
    }

    private AudioTrack sonido;

    /** Reproduce un WAV mono de 16 bits a 44100 Hz (con cabecera de 44 bytes); corta el anterior. */
    public synchronized void sonar(byte[] wav) {
        try {
            if (sonido != null) {
                sonido.release();
                sonido = null;
            }
            int n = wav.length - 44;
            AudioTrack s = new AudioTrack.Builder()
                .setAudioAttributes(new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                .setAudioFormat(new AudioFormat.Builder()
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(44100)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(n).build();
            s.write(wav, 44, n);
            s.play();
            sonido = s;
        } catch (Exception e) {
            // Sin sonido no pasa nada.
        }
    }

    /** Abre un enlace con la app que lo maneje (Discord si está instalada, si no el navegador). */
    public String abrirEnlace(final String url) {
        try {
            Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
            return "";
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }

    // ───────────── Actualizaciones (se llaman fuera del hilo de la interfaz) ─────────────

    private static HttpURLConnection conectar(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(20000);
        c.setReadTimeout(60000);
        c.setInstanceFollowRedirects(true);
        c.setRequestProperty("User-Agent", "Starlogs");
        c.setRequestProperty("Accept", "application/vnd.github+json");
        return c;
    }

    /** Contenido de una dirección https, o null si no se pudo bajar o pasa del máximo. */
    public byte[] leerUrl(String url, int maximo) {
        HttpURLConnection c = null;
        try {
            c = conectar(url);
            if (c.getResponseCode() != 200) {
                return null;
            }
            try (InputStream in = c.getInputStream()) {
                return leerTodo(in, maximo);
            }
        } catch (Exception e) {
            return null;
        } finally {
            if (c != null) {
                c.disconnect();
            }
        }
    }

    /** Envía datos por POST y devuelve la respuesta, o null si falló. */
    public byte[] enviar(String url, String tipo, byte[] cuerpo) {
        HttpURLConnection c = null;
        try {
            c = conectar(url);
            c.setRequestMethod("POST");
            c.setDoOutput(true);
            c.setRequestProperty("Content-Type", tipo);
            c.setRequestProperty("Accept", "*/*");
            c.setFixedLengthStreamingMode(cuerpo.length);
            try (OutputStream o = c.getOutputStream()) {
                o.write(cuerpo);
            }
            if (c.getResponseCode() != 200) {
                return null;
            }
            try (InputStream in = c.getInputStream()) {
                return leerTodo(in, 65536);
            }
        } catch (Exception e) {
            return null;
        } finally {
            if (c != null) {
                c.disconnect();
            }
        }
    }

    /** Baja una dirección a un archivo. */
    public boolean bajar(String url, String destino) {
        HttpURLConnection c = null;
        try {
            c = conectar(url);
            c.setRequestProperty("Accept", "application/octet-stream");
            if (c.getResponseCode() != 200) {
                return false;
            }
            try (InputStream in = c.getInputStream(); OutputStream o = new FileOutputStream(destino)) {
                byte[] buf = new byte[65536];
                int n;
                while ((n = in.read(buf)) > 0) {
                    o.write(buf, 0, n);
                }
            }
            return true;
        } catch (Exception e) {
            return false;
        } finally {
            if (c != null) {
                c.disconnect();
            }
        }
    }

    /** Huella SHA-256 en hexadecimal, o null si no se pudo leer. */
    public String sha256(String ruta) {
        try (InputStream in = new FileInputStream(ruta)) {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) {
                md.update(buf, 0, n);
            }
            StringBuilder sb = new StringBuilder();
            for (byte b : md.digest()) {
                sb.append(String.format("%02x", b));
            }
            return sb.toString();
        } catch (Exception e) {
            return null;
        }
    }

    /**
     * Abre el instalador de Android con el APK bajado. Devuelve "" si se abrió, "permiso" si
     * antes hay que permitir que la app instale (se abre esa pantalla), o el motivo del error.
     */
    public String instalar(String ruta) {
        try {
            if (!getPackageManager().canRequestPackageInstalls()) {
                final Intent s = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName()));
                runOnUiThread(new Runnable() { public void run() { startActivity(s); } });
                return "permiso";
            }
            final Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(Archivos.direccion(this, new File(ruta)), "application/vnd.android.package-archive");
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            runOnUiThread(new Runnable() { public void run() { startActivity(i); } });
            return "";
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }
}
