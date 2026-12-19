package survarium.upgrade
{
   import flash.display.Sprite;
   import survarium.data.LocalizationData;

   // The owned workshop's way to the range (UpgradeWindow.showRangeStrip): the sandbox's round picker
   // (RoundPicker) and its Go (SandboxPanel.goButton: a SightButton 260 x 38, its text), in a strip in
   // the look of the second sight's (SecondSightPanel), above the band where that strip and the
   // preview hint show below the model.
   public class RangeStrip extends Sprite
   {
      public static const WIDTH:int = 740;

      public static const HEIGHT:int = SecondSightPanel.HEIGHT;

      public var picker:RoundPicker;

      public var goButton:SightButton;

      public function RangeStrip()
      {
         super();
         visible = false;
         graphics.beginFill(0x344047);
         graphics.drawRect(0,0,WIDTH,HEIGHT);
         graphics.endFill();
         graphics.beginFill(0x090F14);
         graphics.drawRect(2,2,WIDTH - 4,HEIGHT - 4);
         graphics.endFill();
         picker = new RoundPicker("range");
         addChild(picker);
         goButton = new SightButton(260,38);
         goButton.name = "rangeGo";
         goButton.x = 472;
         goButton.y = 8;
         addChild(goButton);
      }

      // Shows the round chosen (its dict id, 0 none known) and whether there is another to step to.
      public function show(round:int, rounds:int) : void
      {
         visible = true;
         picker.show(round,rounds);
         goButton.text = LocalizationData.getName("st_srp_range_go");
         goButton.enabled = true;
      }
   }
}
