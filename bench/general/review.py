"""Registrar una revisión sin modificar respuesta, traza ni veredicto automático."""
import argparse
from pathlib import Path
import time

from run import load, report, save
from scenarios import CASES


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', required=True, type=Path)
    parser.add_argument('--case', required=True, choices=[case['id'] for case in CASES])
    parser.add_argument('--variant', required=True, choices=['native', 'unicorn'])
    parser.add_argument('--status', required=True, choices=['correct', 'partial', 'incorrect'])
    parser.add_argument('--reason', required=True)
    parser.add_argument('--source', required=True, help='Fuente/pasaje cotejado por la persona')
    args = parser.parse_args()
    attempts = sorted((args.run / 'attempts' / args.case / args.variant).glob('*/result.json'))
    if not attempts:
        parser.error('No existe un intento terminado')
    latest = attempts[-1]
    if load(latest)['grade']['status'] == 'invalid':
        parser.error('Un problema de aislamiento/infraestructura exige repetir el intento')
    reviews = list(latest.parent.glob('review-*.json'))
    save(latest.parent / f'review-{len(reviews) + 1:03}.json', {
        'status': args.status, 'reason': args.reason, 'source': args.source,
        'reviewer': 'human', 'at': time.time()})
    report(args.run)


if __name__ == '__main__':
    main()
