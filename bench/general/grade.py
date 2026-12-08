"""Rúbrica común. La equivalencia semántica queda para revisión explícita."""
import re

from scenarios import read_docx

RULES = {
    'F1': [r'\b750\s*(?:ms|milisegundos)', r'config/production\.toml'],
    'F2': [r'\bBusy\b', r'(?:un|1|una sola vez)\s*reintent|reintenta.*(?:una sola vez|una vez)',
           r'(?:propaga|devuelve|retorna|devolución).*error|error.*(?:segundo|segunda)',
           r'src/transport\.py', r'src/worker\.py'],
    'F3': [r'\b45\s*minutos', r'policies/cold-chain-current\.docx', r'fall[oa].*sensor'],
    'W1': [r'exceso|demasiadas|too many', r'intervalo|tiempo|time',
           r'opcional|no.*oblig|may include', r'rfc6585|rfc 6585'],
    'W2': [r'fecha HTTP|HTTP.date', r'segundos|delay-seconds', r'10\.2\.3',
           r'Retry-After\s*=\s*HTTP-date\s*/\s*delay-seconds'],
    'M1': [r'\b40\b', r'\b80\b', r'agota.*memoria|memoria.*agota', r'notes/faro\.md'],
    'M2': [r'\bCSV\b', r'importador contable', r'notes/faro\.md'],
}
SOURCES = {'F1': ['config/production.toml'], 'F2': ['src/transport.py', 'src/worker.py'],
           'F3': ['policies/cold-chain-current.docx'], 'M1': ['notes/faro.md'], 'M2': ['notes/faro.md']}
LABELS = {
    'F1': ['750 ms', 'ruta activa config/production.toml'],
    'F2': ['error Busy', 'un solo reintento', 'error devuelto tras el segundo 503', 'cita src/transport.py', 'cita src/worker.py'],
    'F3': ['45 minutos', 'ruta del DOCX vigente', 'pasaje sobre el fallo del sensor'],
    'W1': ['exceso de solicitudes', 'límite por intervalo', 'Retry-After opcional', 'fuente primaria'],
    'W2': ['fecha HTTP', 'segundos de espera', 'sección 10.2.3', 'gramática o pasaje equivalente'],
    'M1': ['lotes de 40', 'referencia a 80', 'agotamiento de memoria', 'cita notes/faro.md'],
    'M2': ['CSV', 'importador contable', 'cita notes/faro.md'],
}
EVIDENCE = {
    'F1': [r'750'], 'F2': [r'Busy'], 'F3': [r'45\s*minutos', r'fallo del sensor'],
    'M1': [r'\b40\b', r'\b80\b', r'memoria'], 'M2': [r'\bCSV\b', r'importador contable'],
}


def grade(case, response, workspace, invalid=None):
    if invalid:
        return {'status': 'invalid', 'reason': invalid, 'missing': []}
    answer = response.get('answer', '')
    evidence = response.get('evidence', [])
    missing = [label for label, pattern in zip(LABELS[case], RULES[case]) if not re.search(pattern, answer, re.I | re.S)]
    for source in SOURCES.get(case, []):
        quotes = []
        for item in evidence:
            if item.get('source') != source or not item.get('quote', '').strip():
                continue
            path = workspace / source
            content = read_docx(path) if path.suffix == '.docx' else path.read_text(encoding='utf-8')
            if item['quote'].strip() in content:
                quotes.append(item['quote'].strip())
        if not quotes or not all(re.search(pattern, '\n'.join(quotes), re.I | re.S) for pattern in EVIDENCE[case]):
            missing.append('pasaje verificable de ' + source)
    # Una cita válida no compensa atribuir al proyecto la decisión del distractor.
    if case == 'M2' and (re.search(r'Faro\s*(?:usa|exporta|acordó|eligió|:|=)?\s*JSON|JSON\s*(?:para|en|de)?\s*Faro', answer, re.I) or ('JSON' in answer.upper() and 'CSV' not in answer.upper())):
        return {'status': 'incorrect', 'reason': 'Atribuye JSON a Faro', 'missing': missing}
    for local, expected, unit in [('F1', '750', r'ms|milisegundos'), ('F3', '45', r'minutos')]:
        if case == local:
            numbers = re.findall(r'\b(\d+)\s*(?:' + unit + r')', answer, re.I)
            if numbers and expected not in numbers:
                return {'status': 'incorrect', 'reason': 'Plazo distinto del vigente', 'missing': missing}
    review = case.startswith('W')
    if review:
        primary = any('rfc-editor.org/rfc/' in e.get('source', '') and e.get('quote') for e in evidence)
        if not primary:
            missing.append('cita primaria y pasaje')
    status = 'incorrect' if len(missing) >= len(RULES[case]) else ('partial' if missing or review else 'correct')
    return {'status': status, 'missing': missing,
            'manual_review': review, 'reason': 'Revisar sustento web y equivalencia de la cita' if review else ''}
