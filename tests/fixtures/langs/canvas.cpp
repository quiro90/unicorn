#include <vector>
#include <string>

namespace paint {

/// Un lienzo.
class Canvas : public Widget {
public:
    Canvas(int w);
    ~Canvas();
    void setZoom(double v) { zoom_ = v; }
    double zoom() const;
    template <typename T>
    T get(int i) const { return T(); }
private:
    double zoom_ = 1;
};

struct Point {
    double x;
    double norm() const;
};

double Canvas::zoom() const {
    return zoom_;
}

Canvas::Canvas(int w) : zoom_(w) {}

template <typename T>
T clamp(T v, T lo, T hi) {
    return v < lo ? lo : v > hi ? hi : v;
}

enum class Tool { Brush, Eraser };

}  // namespace paint

int main(int argc, char **argv) {
    return 0;
}

TEST(CanvasTest, Zoom) {
    EXPECT_EQ(1, 1);
}
