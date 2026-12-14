    def test_intel_hybrid_cpu_fits_a_laptop_with_a_hybrid_model(self):
        self.machine.cpu("GenuineIntel", 6, 189)
        self.assertNotIn("intel-hybrid-cpu", self.found())
        self.machine.battery()
        self.assertIn("intel-hybrid-cpu", self.found())

    def test_intel_hybrid_cpu_skips_a_tiger_lake_and_an_amd_with_the_same_model(self):
        self.machine.battery()
        self.machine.cpu("GenuineIntel", 6, 140)
        self.assertNotIn("intel-hybrid-cpu", self.found())
        self.machine.cpu("AuthenticAMD", 6, 170)
        self.assertNotIn("intel-hybrid-cpu", self.found())

