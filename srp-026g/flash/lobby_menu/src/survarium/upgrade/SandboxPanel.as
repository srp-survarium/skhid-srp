package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;

   // The shooting range sandbox's strip below the model (UpgradeWindow.openSandbox), in the look of
   // the second sight's (SecondSightPanel): the round the weapon is loaded with, with its arrows
   // (the rounds the weapon takes, round the list), then Reset and "Go to shooting range". The
   // window's own footer button is its Close.
   public class SandboxPanel extends Sprite
   {
      public static const WIDTH:int = SecondSightPanel.WIDTH;

      public static const HEIGHT:int = SecondSightPanel.HEIGHT;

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
         ammoLabel = SightButton.field(this,"sandboxAmmoLabel",8,12,132);
         prevRound = button("sandboxPrevRound",146,38);
         roundName = SightButton.field(this,"sandboxRound",190,12,224);
         nextRound = button("sandboxNextRound",420,38);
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
      // whether Go may be pressed now.
      public function show(round:int, rounds:int, canGo:Boolean) : void
      {
         visible = true;
         SightButton.fit(ammoLabel,LocalizationData.getName("st_srp_range_ammo"),0xDCE2E4,20);
         var description:Object = round != 0 ? ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(round) : null;
         SightButton.fit(roundName,description != null ? String(description.name) : "-",0xF5D6A0,19);
         prevRound.text = "<";
         nextRound.text = ">";
         prevRound.enabled = nextRound.enabled = rounds > 1;
         resetButton.text = LocalizationData.getName("st_srp_range_reset");
         goButton.text = LocalizationData.getName("st_srp_range_go");
         goButton.enabled = canGo;
      }
   }
}
