package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;

   // The shooting range's round picker: "Ammunition", the round's name between its arrows (the
   // rounds the weapon takes, round the list). One control for both strips below the model: the
   // sandbox's (SandboxPanel) and the owned workshop's (RangeStrip). It shows; the strip's owner
   // holds the round and steps it on the arrows' clicks.
   public class RoundPicker extends Sprite
   {
      // From the strip's left edge to the right arrow's right edge.
      public static const WIDTH:int = 458;

      public var ammoLabel:TextField;

      public var roundName:TextField;

      public var prevRound:SightButton;

      public var nextRound:SightButton;

      public function RoundPicker(prefix:String)
      {
         super();
         ammoLabel = SightButton.field(this,prefix + "AmmoLabel",8,12,132);
         prevRound = button(prefix + "PrevRound",146);
         roundName = SightButton.field(this,prefix + "Round",190,12,224);
         nextRound = button(prefix + "NextRound",420);
      }

      private function button(id:String, x:int) : SightButton
      {
         var made:SightButton = new SightButton(38,38);
         made.name = id;
         made.x = x;
         made.y = 8;
         addChild(made);
         return made;
      }

      // Shows the round (its dict id, 0 none known) and whether there is another to step to; a long
      // name is made smaller to fit, down to 12 px (SightButton.fit).
      public function show(round:int, rounds:int) : void
      {
         SightButton.fit(ammoLabel,LocalizationData.getName("st_srp_range_ammo"),0xDCE2E4,20);
         var description:Object = round != 0 ? ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(round) : null;
         SightButton.fit(roundName,description != null ? String(description.name) : "-",0xF5D6A0,19);
         prevRound.text = "<";
         nextRound.text = ">";
         prevRound.enabled = nextRound.enabled = rounds > 1;
      }
   }
}
