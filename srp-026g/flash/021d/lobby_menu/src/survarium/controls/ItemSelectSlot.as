package survarium.controls
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import scaleform.clik.controls.ListItemRenderer;
   
   public class ItemSelectSlot extends ListItemRenderer
   {
      
      public var txtCount:TextField;
      
      public var container:Sprite;
      
      protected var _content:Sprite;
      
      public function ItemSelectSlot()
      {
         super();
         _stateMap = {
            "up":["up"],
            "over":["over"],
            "down":["down"],
            "release":["over"],
            "out":["up"],
            "disabled":["disabled"],
            "selecting":["over"]
         };
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         this.container.mouseEnabled = false;
         mouseChildren = false;
      }
      
      public function get content() : Sprite
      {
         return this._content;
      }
      
      public function set content(param1:Sprite) : void
      {
         if(this._content)
         {
            this.container.removeChild(this._content);
         }
         this._content = param1;
         if(this._content)
         {
            this.container.addChild(this._content);
         }
      }
      
      override public function setData(param1:Object) : void
      {
         if(Boolean(param1) && param1.enabled != undefined)
         {
            enabled = param1.enabled;
         }
         this.data = param1;
         tipEnabled = true;
         mouseEnabled = true;
      }
      
      override protected function setState(param1:String) : void
      {
         var _loc6_:String = null;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:String = null;
         if(Boolean(_data) && _data is Object)
         {
            _state = param1;
         }
         var _loc2_:Vector.<String> = getStatePrefixes();
         var _loc3_:Array = _stateMap[param1];
         if(_loc3_ == null || _loc3_.length == 0)
         {
            return;
         }
         var _loc4_:uint = _loc2_.length;
         var _loc5_:uint = 0;
         while(_loc5_ < _loc4_)
         {
            _loc6_ = _loc2_[_loc5_];
            _loc7_ = _loc3_.length;
            _loc8_ = 0;
            while(_loc8_ < _loc7_)
            {
               _loc9_ = _loc6_ + _loc3_[_loc8_];
               if(_labelHash[_loc9_])
               {
                  _newFrame = _loc9_;
                  invalidateState();
                  return;
               }
               _loc8_++;
            }
            _loc5_++;
         }
      }
      
      override protected function updateText() : void
      {
         var _loc1_:Number = NaN;
         mouseChildren = false;
         if(_data != null)
         {
            if(this.content != _data.icon)
            {
               this.content = _data.icon;
            }
            if(this._content)
            {
               _loc1_ = Math.min(120 / this._content.width,80 / this._content.height);
               this.container.scaleX = _loc1_;
               this.container.scaleY = _loc1_;
               this.container.x = 0;
               this.container.y = 16;
            }
            if(this.txtCount)
            {
               if(_data.is_stack)
               {
                  this.txtCount.text = data.condition_or_stack;
               }
               else
               {
                  this.txtCount.text = "";
               }
            }
         }
         else
         {
            this.content = null;
            if(this.txtCount)
            {
               this.txtCount.text = "";
            }
         }
      }
   }
}

