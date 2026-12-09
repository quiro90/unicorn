"""Las dos ubicaciones fijas del bench: la raíz de trabajo, fuera del checkout, y los resultados, dentro."""
import os
from pathlib import Path

# Una sola raíz para todos los agentes: corridas, corpus, perfiles y el código de Godot (una vez por
# equipo). Tiene que estar en el mismo volumen que Unicorn para compartir los modelos por hardlink.
WORK_ROOT = (Path(os.environ.get('SystemDrive', 'C:') + os.sep) if os.name == 'nt' else Path.home()) / 'unicorn-bench'
# Lo único que queda en el repo: un resumen por corrida con tablas y observaciones.
RESULTS = Path(__file__).resolve().parent.parent / 'resultados'
