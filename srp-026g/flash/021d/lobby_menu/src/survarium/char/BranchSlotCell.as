package survarium.char
{
   import flash.display.MovieClip;
   
   public class BranchSlotCell extends BranchSlot
   {
      
      public var perk_mc:MovieClip;
      
      private var _iconId:int;
      
      public function BranchSlotCell()
      {
         super();
      }
      
      public function set iconId(param1:uint) : void
      {
         this._iconId = param1;
      }
      
      override public function toString() : String
      {
         return "[BranchSlotCell " + name + "]";
      }
      
      override protected function updateSlot() : void
      {
         mouseChildren = false;
         if(this.perk_mc)
         {
            this.perk_mc.gotoAndStop(this._iconId);
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         mouseChildren = false;
         mouseEnabled = true;
      }
   }
}

