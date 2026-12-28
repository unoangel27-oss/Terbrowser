use rango::{Color, Propiedad};

fn main() {
    // Tamaño: min 1px, max 300px.
    let tamaño = Propiedad::desde_declaracion("font-size", "[min: 1px | max: 300px]").unwrap();
    let v = tamaño.calcular(0.8);
    println!("Tamaño al 80%: {}{}", v.numero, v.unidad.como_texto());

    // Posicion X: min 0, max 500.
    let pos_x = Propiedad::desde_declaracion("pos-x", "[min: 0px | max: 500px]").unwrap();
    let px = pos_x.calcular(0.5);
    println!("Posicion X al 50%: {}{}", px.numero, px.unidad.como_texto());

    // Rotacion: min 0deg, max 360deg.
    let rot = Propiedad::desde_declaracion("rotate", "[min: 0deg | max: 360deg]").unwrap();
    let r = rot.calcular(0.25);
    println!("Rotacion al 25%: {}{}", r.numero, r.unidad.como_texto());

    // Opacidad: min 0, max 1.
    let op = Propiedad::desde_declaracion("opacity", "[min: 0 | max: 1]").unwrap();
    let o = op.calcular(0.6);
    println!("Opacidad al 60%: {}", o.numero);

    // Color intermedio rojo -> azul.
    let a = Color::desde_hex("#ff0000").unwrap();
    let b = Color::desde_hex("#0000ff").unwrap();
    let c = Color::interpolar(a, b, 0.5);
    println!("Color intermedio: {}", c.a_hex());
}
