package com.luckyserval.wcsheetmaker;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

/**
 * Da a otras apps (Discord, el instalador de Android) acceso de sólo lectura a los archivos de
 * la carpeta para compartir, y sólo cuando la app se lo concede en un Intent.
 */
public class Archivos extends ContentProvider {
    public static final String AUTORIDAD = "com.luckyserval.wcsheetmaker.archivos";
    public static final String CARPETA = "compartir";

    public static Uri direccion(File f) {
        return new Uri.Builder().scheme("content").authority(AUTORIDAD).appendPath(f.getName()).build();
    }

    /** Sólo archivos sueltos de la carpeta para compartir: nada de rutas ni archivos ocultos. */
    private File archivo(Uri u) throws FileNotFoundException {
        String n = u.getLastPathSegment();
        if (n == null || n.isEmpty() || n.contains("/") || n.startsWith(".") || u.getPathSegments().size() != 1) {
            throw new FileNotFoundException();
        }
        File f = new File(new File(getContext().getCacheDir(), CARPETA), n);
        if (!f.isFile()) {
            throw new FileNotFoundException();
        }
        return f;
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri u) {
        String n = String.valueOf(u.getLastPathSegment()).toLowerCase();
        if (n.endsWith(".png")) return "image/png";
        if (n.endsWith(".pdf")) return "application/pdf";
        if (n.endsWith(".apk")) return "application/vnd.android.package-archive";
        return "application/octet-stream";
    }

    @Override
    public ParcelFileDescriptor openFile(Uri u, String modo) throws FileNotFoundException {
        if (!"r".equals(modo)) {
            throw new FileNotFoundException("Sólo lectura");
        }
        return ParcelFileDescriptor.open(archivo(u), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Cursor query(Uri u, String[] columnas, String seleccion, String[] args, String orden) {
        File f;
        try {
            f = archivo(u);
        } catch (FileNotFoundException e) {
            return null;
        }
        if (columnas == null) {
            columnas = new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        }
        MatrixCursor c = new MatrixCursor(columnas, 1);
        Object[] fila = new Object[columnas.length];
        for (int i = 0; i < columnas.length; i++) {
            if (OpenableColumns.DISPLAY_NAME.equals(columnas[i])) fila[i] = f.getName();
            else if (OpenableColumns.SIZE.equals(columnas[i])) fila[i] = f.length();
        }
        c.addRow(fila);
        return c;
    }

    @Override
    public Uri insert(Uri u, ContentValues v) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri u, String s, String[] a) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri u, ContentValues v, String s, String[] a) {
        throw new UnsupportedOperationException();
    }
}
