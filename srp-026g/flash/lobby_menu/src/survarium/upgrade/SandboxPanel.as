package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // The shooting range sandbox's strip below the model (UpgradeWindow.openSandbox), in the look of
   // the second sight's (SecondSightPanel): the round the weapon is loaded with (RoundPicker), then
   // Reset and "Go to shooting range". The window's own footer button is its Close.
   public class SandboxPanel extends Sprite
   {
      public static const WIDTH:int = SecondSightPanel.WIDTH;

      public static const HEIGHT:int = SecondSightPanel.HEIGHT;

      public var picker:RoundPicker;

      public var ammoLabel:TextField;

      public var roundName:TextField;

      public var prevRound:SightButton;

      public var nextRound:SightButton;

      public var resetButton:SightButton;

      public var goButton:SightButton;

      public function SandboxPanel()
      {
         super();
         visible = false;
         graphics.beginFill(0x344047);
         graphics.drawRect(0,0,WIDTH,HEIGHT);
         graphics.endFill();
         graphics.beginFill(0x090F14);
         graphics.drawRect(2,2,WIDTH - 4,HEIGHT - 4);
         graphics.endFill();
         picker = new RoundPicker("sandbox");
         addChild(picker);
         ammoLabel = picker.ammoLabel;
         roundName = picker.roundName;
         prevRound = picker.prevRound;
         nextRound = picker.nextRound;
         resetButton = button("sandboxReset",472,150);
         goButton = button("sandboxGo",628,260);
      }

      private function button(id:String, x:int, w:int) : SightButton
      {
         var made:SightButton = new SightButton(w,38);
         made.name = id;
         made.x = x;
         made.y = 8;
         addChild(made);
         return made;
      }

      // Shows the round (its dict id, 0 none known) and whether there is another to step to, and
      // whether Go may be pressed now; `desk`: Go takes the weapon at the shooting range's desk.
      public function show(round:int, rounds:int, canGo:Boolean, desk:Boolean = false) : void
      {
         visible = true;
         picker.show(round,rounds);
         resetButton.text = LocalizationData.getName("st_srp_range_reset");
         goButton.text = LocalizationData.getName(desk ? "st_srp_desk_take" : "st_srp_range_go");
         goButton.enabled = canGo;
      }
   }
}
