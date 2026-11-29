import 'dart:math';

const double kMaxZoom = 8.0;

/// Ventana de visualizacion con zoom.
class Viewport {
  double _zoom = 1;

  Viewport(this._zoom);

  factory Viewport.unit() => Viewport(1);

  /// Cambia el zoom dentro de los limites.
  void setZoom(double value) {
    _zoom = min(max(value, 0.1), kMaxZoom);
  }

  double get zoom => _zoom;
}

void main() {
  final v = Viewport.unit();
  v.setZoom(2);
}
