import runpy
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

module = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'scripts/conectar_ia.py'))


class DockerMapping(unittest.TestCase):
    def test_port(self):
        ports = {'8000/tcp': [{'HostIp': '127.0.0.1', 'HostPort': '3001'}],
                 '9999/tcp': None, '3001/udp': [{'HostIp': '127.0.0.1', 'HostPort': '3001'}]}
        self.assertEqual(module['resolve']({'abc': ports}, 3001), ('abc', 8000))
        for candidates in ({}, {'a': ports, 'b': ports}, {'c': {'8000/tcp': [
                {'HostIp': '192.168.1.1', 'HostPort': '3001'}]}}):
            with self.assertRaises(SystemExit):
                module['resolve'](candidates, 3001)

    def test_override(self):
        with TemporaryDirectory() as tmp:
            dest = Path(tmp) / 'compose.override.yaml'
            module['save'](dest, 8000)
            self.assertIn('http://taverna-ia.invalid:8000/v1', dest.read_text())
            self.assertNotIn('AI_API_KEY', dest.read_text())
            self.assertNotIn('AI_MODE:', dest.read_text())
            mapped = module['override'](8000, 3001)
            self.assertIn('AI_DOCKER_HOST_PORT: "3001"', mapped)
            self.assertIn('http://taverna-ia.invalid:8000/v1', mapped)
            module['save'](dest, 8000)
            dest.write_text('configuração minha')
            with self.assertRaises(SystemExit):
                module['save'](dest, 9000)
            self.assertEqual(dest.read_text(), 'configuração minha')


if __name__ == '__main__':
    unittest.main()
