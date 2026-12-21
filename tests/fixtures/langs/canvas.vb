Imports System
Imports System.Collections.Generic

Namespace Paint
    ''' <summary>Un lienzo.</summary>
    Public Class Canvas
        Private _zoom As Double = 1

        Public Sub New(zoom As Double)
            _zoom = zoom
        End Sub

        Public Property Zoom As Double

        Public Sub SetZoom(v As Double)
            _zoom = v
        End Sub

        Public Function Scale() As Double
            Return _zoom * 2
        End Function
    End Class

    Public Module Helpers
        Public Function Add(a As Integer, b As Integer) As Integer
            Return a + b
        End Function
    End Module

    Public Interface IShape
        Function Area() As Double
    End Interface

    Public Enum Tool
        Brush
        Eraser
    End Enum

    Public Structure Point
        Public X As Double
    End Structure
End Namespace

<TestClass>
Public Class CanvasTests
    <TestMethod>
    Public Sub ZoomStartsAtOne()
    End Sub
End Class
