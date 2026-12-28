//! CLI de Terbrowser.
//!
//! Uso:
//!   terbrowser <archivo.html> [-o salida.png] [--width N] [--height N]

use std::path::PathBuf;
use std::process::ExitCode;

const USO: &str = "Uso: terbrowser <archivo.html> [-o salida.png] [--width N] [--height N]\n\
\n\
Opciones:\n\
  -o, --output <ruta>   PNG de salida (por defecto: <archivo>.png)\n\
      --width <N>       Ancho de la imagen en pixeles (por defecto: 800)\n\
      --height <N>      Alto de la imagen en pixeles (por defecto: 600)\n\
  -h, --help            Muestra esta ayuda";

fn parsear_u32(nombre: &str, valor: &str) -> Result<u32, String> {
    let n: u32 = valor
        .parse()
        .map_err(|_| format!("valor invalido para {}: {}", nombre, valor))?;
    if n == 0 {
        return Err(format!("{} debe ser mayor que 0", nombre));
    }
    Ok(n)
}

fn ejecutar(args: &[String]) -> Result<(), String> {
    let mut entrada: Option<PathBuf> = None;
    let mut salida: Option<PathBuf> = None;
    let mut ancho: u32 = 800;
    let mut alto: u32 = 600;
    let mut i = 0usize;
    while i < args.len() {
        let a = &args[i];
        let mut siguiente = |nombre: &str| -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("falta el valor de {}", nombre))
        };
        match a.as_str() {
            "-h" | "--help" => {
                println!("{}", USO);
                return Ok(());
            }
            "-o" | "--output" | "--salida" => {
                let v = siguiente(a)?;
                salida = Some(PathBuf::from(v));
            }
            "--width" | "--ancho" => {
                let v = siguiente(a)?;
                ancho = parsear_u32(a, &v)?;
            }
            "--height" | "--alto" => {
                let v = siguiente(a)?;
                alto = parsear_u32(a, &v)?;
            }
            s if s.starts_with("--width=") => {
                ancho = parsear_u32("--width", &s["--width=".len()..])?;
            }
            s if s.starts_with("--height=") => {
                alto = parsear_u32("--height", &s["--height=".len()..])?;
            }
            s if s.starts_with("--ancho=") => {
                ancho = parsear_u32("--ancho", &s["--ancho=".len()..])?;
            }
            s if s.starts_with("--alto=") => {
                alto = parsear_u32("--alto", &s["--alto=".len()..])?;
            }
            s if s.starts_with('-') => {
                return Err(format!("opcion desconocida: {}\n{}", s, USO));
            }
            s => {
                if entrada.is_some() {
                    return Err(format!("sobra un argumento: {}\n{}", s, USO));
                }
                entrada = Some(PathBuf::from(s));
            }
        }
        i += 1;
    }

    let entrada = match entrada {
        Some(e) => e,
        None => return Err(format!("falta el archivo HTML\n{}", USO)),
    };
    let salida = match salida {
        Some(s) => s,
        None => {
            let mut p = entrada.clone();
            p.set_extension("png");
            p
        }
    };

    motor::render_archivo(&entrada, &salida, ancho, alto)?;
    println!("PNG escrito en {} ({}x{})", salida.display(), ancho, alto);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{}", USO);
        return ExitCode::from(2);
    }
    match ejecutar(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("terbrowser: {}", e);
            ExitCode::from(2)
        }
    }
}
