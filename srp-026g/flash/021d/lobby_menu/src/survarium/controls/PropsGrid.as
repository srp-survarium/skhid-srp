package survarium.controls
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.core.UIComponent;
   
   public class PropsGrid extends UIComponent
   {
      
      public var _prop0:MovieClip;
      
      public var _prop1:MovieClip;
      
      public var _prop2:MovieClip;
      
      public var _prop3:MovieClip;
      
      public var _prop4:MovieClip;
      
      public var _prop5:MovieClip;
      
      public function PropsGrid()
      {
         super();
         addEventListener(MouseEvent.CLICK,this.changeFocusIn,false,0,true);
      }
      
      public function combineDescription(param1:Array) : void
      {
         var _loc2_:int = 0;
         var _loc3_:int = 0;
         var _loc5_:* = undefined;
         var _loc6_:Object = null;
         var _loc7_:MovieClip = null;
         var _loc8_:TextField = null;
         var _loc9_:TextField = null;
         var _loc10_:ToolTip = null;
         var _loc11_:Array = null;
         var _loc12_:Boolean = false;
         var _loc13_:int = 0;
         _loc2_ = param1.length - 1;
         _loc3_ = 0;
         var _loc4_:int = 0;
         for(_loc5_ in param1)
         {
            if(_loc3_ >= 6)
            {
               break;
            }
            _loc6_ = param1[_loc5_];
            _loc7_ = this["_prop" + _loc3_];
            _loc8_ = this["_prop" + _loc3_]["_textL"];
            _loc9_ = this["_prop" + _loc3_]["_textR"];
            _loc10_ = this["_prop" + _loc3_]["_propIcon"];
            if(_loc10_)
            {
               _loc10_.tipData = {"name":_loc6_.prop_name};
               _loc11_ = _loc10_.currentLabels;
               _loc12_ = false;
               if(_loc6_.prop_icon != undefined)
               {
                  _loc10_.gotoAndStop(_loc6_.prop_icon);
               }
               else
               {
                  _loc10_.gotoAndStop("unknown");
               }
            }
            addChild(_loc7_);
            _loc8_.text = String(_loc6_.prop_name);
            _loc9_.text = String(_loc6_.prop_value);
            _loc9_.mouseEnabled = false;
            _loc10_.mouseChildren = false;
            _loc7_.mouseEnabled = false;
            if(_loc3_ == 2 || _loc3_ == 5 || _loc3_ == _loc2_)
            {
               _loc13_ = Math.round(_loc3_ / 6) * 3;
               _loc4_ = 0;
            }
            _loc3_++;
         }
         while(_loc3_ < 6)
         {
            removeChild(this["_prop" + _loc3_]);
            _loc3_++;
         }
      }
      
      protected function changeFocusIn(param1:Event) : void
      {
         stage.focus = parent;
      }
   }
}

