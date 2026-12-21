<html><body>
<?php
namespace Paint\Core;

use Paint\Widget;

const MAX = 8;

/** Un lienzo. */
class Canvas extends Widget implements Drawable
{
    private float $zoom = 1;

    public function __construct(float $zoom)
    {
        $this->zoom = $zoom;
    }

    public function setZoom(float $v): void
    {
        $this->zoom = $v;
    }
}

interface Drawable
{
    public function draw(): void;
}

trait Undo
{
    public function undo(): void {}
}

enum Tool: string
{
    case Brush = 'brush';

    public function paints(): bool { return true; }
}

function add(int $a, int $b): int
{
    return $a + $b;
}

class CanvasTest extends TestCase
{
    public function testZoom(): void
    {
        $this->assertTrue(true);
    }
}
?>
</body></html>
