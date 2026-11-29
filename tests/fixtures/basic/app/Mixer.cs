using System;

namespace Audio.Core
{
    /// <summary>Mezclador de canales.</summary>
    public class Mixer
    {
        private const double MaxGain = 4.0;
        private double _gain;

        public Mixer(double gain)
        {
            _gain = gain;
        }

        /// <summary>Ajusta la ganancia del mezclador.</summary>
        public void SetGain(double value)
        {
            _gain = Math.Min(value, MaxGain);
        }

        public double Gain => _gain;
    }
}
