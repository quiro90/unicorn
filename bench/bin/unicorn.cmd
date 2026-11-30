@echo off
rem Wrapper del benchmark: registra cada llamada y ejecuta el unicorn real (ver unicorn_wrap.py).
if defined UNICORN_BENCH_PYTHON (
  "%UNICORN_BENCH_PYTHON%" "%~dp0unicorn_wrap.py" %*
) else (
  python "%~dp0unicorn_wrap.py" %*
)
exit /b %ERRORLEVEL%
