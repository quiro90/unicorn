unit Canvas;

interface

uses SysUtils, Classes;

const
  MaxLayers = 8;

type
  { Un lienzo. }
  TCanvas = class(TObject)
  private
    FZoom: Double;
  public
    constructor Create(AZoom: Double);
    procedure SetZoom(V: Double);
    function Zoom: Double;
  end;

function Add(A, B: Integer): Integer;

implementation

constructor TCanvas.Create(AZoom: Double);
begin
  FZoom := AZoom;
end;

procedure TCanvas.SetZoom(V: Double);
begin
  FZoom := V;
end;

function TCanvas.Zoom: Double;
begin
  Result := FZoom;
end;

// Suma dos enteros.
function Add(A, B: Integer): Integer;
begin
  Result := A + B;
end;

end.
