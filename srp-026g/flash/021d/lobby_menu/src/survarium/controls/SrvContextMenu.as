package survarium.controls
{
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.display.Stage;
   import flash.events.MouseEvent;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonBarEvent;
   
   public class SrvContextMenu extends MovieClip
   {
      
      private static var _stage:Stage;
      
      private static var _id:SrvContextMenu;
      
      private static var _pattern:BitmapData;
      
      private static var _functions:Array = [];
      
      private static var spr:Sprite = new Sprite();
      
      public var list:ButtonBar;
      
      public var contextBack:Sprite;
      
      public var selectedBack:Sprite;
      
      public var contextBackOver:Sprite;
      
      public function SrvContextMenu()
      {
         super();
         this.list.addEventListener(ButtonBarEvent.BUTTON_SELECT,this.onSelect);
         this.list.addEventListener(MouseEvent.MOUSE_OVER,this.onButtonMouseOver);
         this.list.addEventListener(MouseEvent.MOUSE_OUT,this.onButtonMouseOut);
         addChildAt(spr,2);
      }
      
      public static function getInstance() : SrvContextMenu
      {
         return _id;
      }
      
      public static function show(param1:Array, param2:int = 0, param3:int = 0) : void
      {
         var _loc5_:Sprite = null;
         var _loc6_:Sprite = null;
         var _loc11_:Graphics = null;
         if(!_id)
         {
            _id = new ContextMenuLobby();
         }
         if(!_stage)
         {
            return;
         }
         _functions.length = 0;
         if(!_id.parent)
         {
            _stage.addEventListener(MouseEvent.MOUSE_DOWN,hideMe);
         }
         _stage.addChild(_id);
         var _loc4_:ButtonBar = _id.list;
         trace("contextShow::",_loc4_.width);
         _loc5_ = _id.contextBack;
         _loc6_ = _id.contextBackOver;
         _loc4_.selectedIndex = -1;
         _loc4_.autoResize = true;
         var _loc7_:Array = [];
         var _loc8_:int = 0;
         while(_loc8_ < param1.length)
         {
            _loc7_[_loc8_] = param1[_loc8_].name;
            _functions[_loc8_] = param1[_loc8_].click_function;
            _loc8_++;
         }
         var _loc9_:uint = 10;
         _loc4_.dataProvider = new DataProvider(_loc7_);
         _loc4_.height = _loc7_.length * 25;
         _loc4_.validateNow();
         _loc4_.x = _stage.mouseX - _loc9_ / 2;
         _loc4_.y = _stage.mouseY - _loc9_;
         if(_loc4_.y < 0)
         {
            _loc4_.y = 4;
         }
         if(_loc4_.x < 0)
         {
            _loc4_.x = 4;
         }
         if(_loc4_.y < 0)
         {
            _loc4_.y = 4;
         }
         var _loc10_:int = _loc4_.getMaxWidth();
         trace("contextShowed::",_loc10_,_loc4_.width);
         _loc4_.width = _loc10_ + 5;
         if(_loc4_.x + _loc10_ > _stage.stageWidth)
         {
            _loc4_.x = _stage.mouseX - _loc10_ + 4;
         }
         if(_loc4_.y + _loc4_.height > _stage.stageHeight)
         {
            _loc4_.y = _stage.mouseY - _loc4_.height - 4;
         }
         _loc5_.x = _loc4_.x;
         _loc5_.y = _loc4_.y - _loc9_;
         _loc5_.height = _loc7_.length * 25 + _loc9_ * 2;
         _loc5_.width = _loc10_;
         _loc6_.x = _loc5_.x + 3;
         _loc6_.y = _loc5_.y + 2;
         _loc6_.height = _loc5_.height - 8;
         _loc6_.width = _loc5_.width - 6;
         if(_pattern)
         {
            spr.alpha = 0.2;
            spr.x = _loc5_.x;
            spr.y = _loc5_.y;
            _loc11_ = spr.graphics;
            _loc11_.clear();
            _loc11_.beginBitmapFill(_pattern,null,true,true);
            _loc11_.drawRect(4,4,_loc5_.width - 8,_loc5_.height - 12);
            _loc11_.endFill();
         }
      }
      
      public static function setPatternt(param1:BitmapData) : void
      {
         if(_pattern == param1)
         {
            return;
         }
         _pattern = param1;
      }
      
      public static function registerStage(param1:Stage) : void
      {
         if(_stage == param1)
         {
            return;
         }
         _stage = param1;
         _stage.addEventListener(MouseEvent.MOUSE_WHEEL,hideMe,true);
      }
      
      protected static function hideMe(param1:MouseEvent) : void
      {
         var _loc2_:ButtonBar = null;
         if(Boolean(_id && param1.target != _id && _id.parent) && Boolean(param1.currentTarget != _id) && !(_id as DisplayObjectContainer).contains(param1.target as DisplayObject))
         {
            _stage.removeChild(_id);
            _stage.removeEventListener(MouseEvent.MOUSE_DOWN,hideMe);
            _loc2_ = _id.list;
            _loc2_.setSize(20,20);
            _loc2_.validateNow();
         }
      }
      
      private function onButtonMouseOut(param1:MouseEvent) : void
      {
         this.selectedBack.visible = false;
      }
      
      private function onButtonMouseOver(param1:MouseEvent) : void
      {
         if(param1.target === this.list)
         {
            return;
         }
         this.selectedBack.visible = true;
         this.selectedBack.y = this.list.y + param1.target.y;
         this.selectedBack.x = this.contextBack.x;
         this.selectedBack.width = this.contextBack.width;
      }
      
      protected function onSelect(param1:ButtonBarEvent) : void
      {
         _stage.removeChild(_id);
         _stage.removeEventListener(MouseEvent.MOUSE_DOWN,hideMe);
         if(_functions[param1.index])
         {
            _functions[param1.index]();
         }
      }
   }
}

