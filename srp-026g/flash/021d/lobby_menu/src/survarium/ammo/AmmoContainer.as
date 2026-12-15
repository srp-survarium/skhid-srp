package survarium.ammo
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   
   public class AmmoContainer extends UIComponent
   {
      
      public var tx_total_label:TextField;
      
      public var money_icon:MovieClip;
      
      public var tx_total:TextField;
      
      public var btn_apply:Button;
      
      public var btn_cancel:Button;
      
      public var mask_mc:Sprite;
      
      protected var start_y:Number = 0;
      
      protected var _shift:int = 0;
      
      public function AmmoContainer()
      {
         super();
         this.start_y = y;
         mask = this.mask_mc;
         addEventListener(FocusEvent.FOCUS_IN,this.onFocusIn);
         addEventListener(FocusEvent.FOCUS_OUT,this.onFocusIn);
      }
      
      private function onFocusIn(param1:FocusEvent) : void
      {
         if(param1.type == FocusEvent.FOCUS_IN)
         {
            MainScene.activePop = this;
         }
         else if(MainScene.activePop == this)
         {
            MainScene.activePop = null;
         }
      }
      
      public function closePopup() : void
      {
         dispatchEvent(new Event(Event.CLOSE,true));
      }
      
      public function set shift(param1:int) : void
      {
         this._shift = param1;
         this.y = this.start_y + param1;
      }
      
      public function get shift() : int
      {
         return this._shift;
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = param1;
         this.mask_mc.y = -(param1 - this.start_y);
      }
   }
}

