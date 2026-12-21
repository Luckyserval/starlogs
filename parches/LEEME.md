# Parches

## i-slint-backend-android-activity

Copia de `i-slint-backend-android-activity` 1.19.1 (de Slint, misma licencia: ver `LICENSES`).
El único cambio está en `java/SlintAndroidJavaHelper.java`, en `SlintInputView`, marcado con
"Warrior Cats Sheet Maker".

Problema: Slint contesta al teclado de Android de forma asíncrona. Si la app tarda un momento
(por ejemplo, al redibujar una ficha larga) y la persona sigue escribiendo, Slint le devuelve
un texto más viejo que el del editor. El original lo reemplazaba entero, se perdía la marca de
la palabra en curso y el teclado volvía a insertar la palabra completa con cada letra
("aguuu" quedaba "aagaguaguuaguuu").

Arreglo: el editor recuerda los textos que mandó a Slint y descarta las respuestas que ya
quedaron viejas. Los cambios que hace la propia app (abrir otro personaje, etc.) se aplican igual.

Al actualizar Slint hay que volver a copiar la versión nueva y repetir el cambio, o quitar el
parche si Slint ya lo corrigió.
